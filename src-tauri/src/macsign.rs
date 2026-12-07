//! macOS: sign every app Nativy builds with one self-signed certificate made
//! on this Mac.
//!
//! Pake signs ad hoc, and an ad-hoc signature is new with every build, so
//! macOS treats a rebuilt app as a different app: it asks again for the
//! camera, microphone and keychain items. macOS ties those to the signing
//! certificate instead when there is one, so a certificate that stays the
//! same keeps them across rebuilds. No Apple account is needed; Gatekeeper
//! does not mind, because an app built on this Mac is not quarantined.
//!
//! The certificate and its key live in a keychain of Nativy's own, with a
//! random password kept next to it, so codesign never asks for the user's
//! login password. The keychain has to be in the user's keychain search list
//! for the Tauri bundler to find the identity, which pake-cli passes through
//! from `APPLE_SIGNING_IDENTITY`.
//!
//! The code compiles on every platform (it only runs programs) so that the
//! Windows and Linux checks cover it too; only macOS calls it.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The certificate's common name, as codesign and Keychain Access show it.
pub const NAME: &str = "Nativy Local App Signing";
/// The certificate is valid for 20 years. codesign refuses an expired one,
/// and a new certificate would make macOS ask for permissions once more.
const DAYS: &str = "7300";
const KEYCHAIN: &str = "nativy-apps.keychain-db";
const PASSWORD: &str = "keychain-password";
/// The system's LibreSSL: Homebrew's OpenSSL 3 writes .p12 files that
/// `security import` rejects.
const OPENSSL: &str = "/usr/bin/openssl";
const SECURITY: &str = "/usr/bin/security";

const OPENSSL_CONFIG: &str = "[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = Nativy Local App Signing
[ext]
basicConstraints = critical, CA:FALSE
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
";

/// The signing identity in Nativy's keychain.
pub struct Identity {
    pub keychain: PathBuf,
    /// The certificate's SHA-1 hash: names the identity without ambiguity.
    pub hash: String,
    /// True when this call made the certificate.
    pub created: bool,
}

/// Make sure the identity exists, unlock its keychain and put that in the
/// user's keychain search list. Returns the value for
/// `APPLE_SIGNING_IDENTITY`.
pub fn prepare(dir: &Path) -> Result<Identity, String> {
    let identity = ensure(dir)?;
    add_to_search_list(&identity.keychain)?;
    Ok(identity)
}

/// Make sure `dir` holds an unlocked keychain with the identity in it;
/// create both when either is missing or broken.
pub fn ensure(dir: &Path) -> Result<Identity, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    // The keychain tools record the path as given; resolve links (such as
    // /var to /private/var) so every lookup names the same file.
    let dir = &std::fs::canonicalize(dir).map_err(|e| format!("Could not find {}: {e}", dir.display()))?;
    let keychain = dir.join(KEYCHAIN);
    let password = std::fs::read_to_string(dir.join(PASSWORD)).ok().map(|p| p.trim().to_string());
    if let (true, Some(password)) = (keychain.exists(), password.filter(|p| !p.is_empty())) {
        if unlock(&keychain, &password).is_ok() {
            if let Some(hash) = find_identity(&keychain) {
                return Ok(Identity { keychain, hash, created: false });
            }
        }
    }
    create(dir, &keychain)?;
    let hash = find_identity(&keychain).ok_or("The new certificate is not usable for code signing.")?;
    Ok(Identity { keychain, hash, created: true })
}

fn create(dir: &Path, keychain: &Path) -> Result<(), String> {
    // Start over: an old keychain may hold a certificate under the same name.
    let _ = command(SECURITY).arg("delete-keychain").arg(keychain).output();
    let _ = std::fs::remove_file(keychain);

    let output = command(OPENSSL).args(["rand", "-hex", "24"]).output().map_err(|e| format!("Could not run openssl: {e}"))?;
    let password = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || password.len() != 48 {
        return Err("Could not make a keychain password with openssl.".into());
    }
    write_private(&dir.join(PASSWORD), &password)?;

    let config = dir.join("certificate.cnf");
    let key = dir.join("key.pem");
    let cert = dir.join("certificate.pem");
    let p12 = dir.join("identity.p12");
    let result = (|| {
        std::fs::write(&config, OPENSSL_CONFIG).map_err(|e| format!("Could not write {}: {e}", config.display()))?;
        command(OPENSSL)
            .args(["req", "-x509", "-newkey", "rsa:2048", "-sha256", "-nodes", "-days", DAYS, "-config"])
            .arg(&config)
            .arg("-keyout")
            .arg(&key)
            .arg("-out")
            .arg(&cert)
            .run("create the certificate")?;
        command(OPENSSL)
            .args(["pkcs12", "-export", "-name", NAME, "-passout", "env:NATIVY_P12_PASSWORD", "-inkey"])
            .arg(&key)
            .arg("-in")
            .arg(&cert)
            .arg("-out")
            .arg(&p12)
            .env("NATIVY_P12_PASSWORD", &password)
            .run("package the certificate")?;
        command(SECURITY).args(["create-keychain", "-p", &password]).arg(keychain).run("create the keychain")?;
        // No options: the keychain does not lock itself after a while or on sleep.
        command(SECURITY).arg("set-keychain-settings").arg(keychain).run("set up the keychain")?;
        unlock(keychain, &password)?;
        command(SECURITY)
            .arg("import")
            .arg(&p12)
            .arg("-k")
            .arg(keychain)
            .args(["-f", "pkcs12", "-P", &password, "-T", "/usr/bin/codesign", "-T", SECURITY])
            .run("import the certificate")?;
        // Let codesign use the key without asking.
        command(SECURITY)
            .args(["set-key-partition-list", "-S", "apple-tool:,apple:,codesign:", "-s", "-k", &password])
            .arg(keychain)
            .run("allow codesign to use the key")
    })();
    for file in [&config, &key, &cert, &p12] {
        let _ = std::fs::remove_file(file);
    }
    result
}

fn unlock(keychain: &Path, password: &str) -> Result<(), String> {
    command(SECURITY).args(["unlock-keychain", "-p", password]).arg(keychain).run("unlock the keychain")
}

/// The hash of the identity named [`NAME`] in `keychain`.
fn find_identity(keychain: &Path) -> Option<String> {
    let output = Command::new(SECURITY).args(["find-identity", "-p", "codesigning"]).arg(keychain).output().ok()?;
    parse_identity(&String::from_utf8_lossy(&output.stdout))
}

/// From `security find-identity` output, the hash on the first line that
/// names [`NAME`]. Self-signed identities are marked not trusted; codesign
/// still uses them.
fn parse_identity(output: &str) -> Option<String> {
    output.lines().find(|l| l.contains(&format!("\"{NAME}\""))).and_then(|line| {
        line.split_whitespace().find(|w| w.len() == 40 && w.chars().all(|c| c.is_ascii_hexdigit())).map(str::to_string)
    })
}

fn add_to_search_list(keychain: &Path) -> Result<(), String> {
    let output = Command::new(SECURITY)
        .args(["list-keychains", "-d", "user"])
        .output()
        .map_err(|e| format!("Could not read the keychain search list: {e}"))?;
    let list = parse_keychain_list(&String::from_utf8_lossy(&output.stdout));
    let ours = keychain.to_string_lossy();
    if list.iter().any(|k| *k == ours) {
        return Ok(());
    }
    command(SECURITY)
        .args(["list-keychains", "-d", "user", "-s"])
        .arg(keychain)
        .args(&list)
        .run("add the keychain to the search list")
}

/// `security list-keychains` prints one quoted path per line; paths may
/// contain spaces (Application Support).
fn parse_keychain_list(output: &str) -> Vec<String> {
    output
        .lines()
        .map(|l| l.trim().trim_matches('"').to_string())
        .filter(|l| !l.is_empty())
        .collect()
}

fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options
        .open(path)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(|e| format!("Could not write {}: {e}", path.display()))
}

fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(std::process::Stdio::null());
    cmd
}

trait Run {
    fn run(&mut self, what: &str) -> Result<(), String>;
}

impl Run for Command {
    /// Run to the end; on failure, say what failed with the program's own
    /// message. Arguments are left out, since some are passwords.
    fn run(&mut self, what: &str) -> Result<(), String> {
        let output = self.output().map_err(|e| format!("Could not {what}: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("Could not {what}: {}", if message.is_empty() { output.status.to_string() } else { message }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_identity_hash() {
        let out = "\nPolicy: Code Signing\n  Matching identities\n  1) 3A1B2C3D4E5F60718293A4B5C6D7E8F901234567 \"Nativy Local App Signing\" (CSSMERR_TP_NOT_TRUSTED)\n     1 identities found\n";
        assert_eq!(parse_identity(out).as_deref(), Some("3A1B2C3D4E5F60718293A4B5C6D7E8F901234567"));
        assert_eq!(parse_identity("  1) 3A1B2C3D4E5F60718293A4B5C6D7E8F901234567 \"Other\"\n"), None);
        assert_eq!(parse_identity("     0 valid identities found\n"), None);
    }

    #[test]
    fn reads_paths_with_spaces() {
        let out = "    \"/Users/a/Library/Keychains/login.keychain-db\"\n    \"/Users/a/Library/Application Support/app.nativy.desktop/signing/nativy-apps.keychain-db\"\n";
        assert_eq!(
            parse_keychain_list(out),
            vec![
                "/Users/a/Library/Keychains/login.keychain-db".to_string(),
                "/Users/a/Library/Application Support/app.nativy.desktop/signing/nativy-apps.keychain-db".to_string(),
            ]
        );
    }

    /// On a real Mac: make the identity, sign a program with it the way the
    /// Tauri bundler does (by hash, through the search list) without any
    /// prompt, and get the same identity back the second time. Compiled
    /// everywhere so every platform's checks cover it; runs in macOS CI.
    #[test]
    #[cfg_attr(not(target_os = "macos"), ignore = "needs macOS")]
    fn signs_with_a_stable_identity() {
        let dir = std::env::temp_dir().join(format!("nativy-macsign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let first = prepare(&dir).expect("create the identity");
        assert!(first.created);
        let second = prepare(&dir).expect("reuse the identity");
        assert!(!second.created);
        assert_eq!(first.hash, second.hash);

        let program = dir.join("true");
        std::fs::copy("/usr/bin/true", &program).expect("copy a program");
        let sign = |identity: &str, keychain: bool| {
            let mut cmd = Command::new("codesign");
            cmd.args(["--force", "--options", "runtime", "--sign", identity]);
            if keychain {
                cmd.arg("--keychain").arg(&first.keychain);
            }
            let out = cmd.arg(&program).output().expect("run codesign");
            format!("{} {}", out.status, String::from_utf8_lossy(&out.stderr).trim())
        };
        // Other ways to name it, only to explain a failure.
        let by_name = sign(NAME, false);
        let by_keychain = sign(&first.hash, true);
        let by_hash = sign(&first.hash, false);
        let details = Command::new("codesign").arg("-dvv").arg(&program).output().expect("run codesign -d");
        let details = String::from_utf8_lossy(&details.stderr).into_owned();
        let report = |args: &[&str]| {
            let out = Command::new(SECURITY).args(args).output().expect("run security");
            String::from_utf8_lossy(&out.stdout).into_owned()
        };
        let context = format!(
            "by hash: {by_hash}\nby name: {by_name}\nwith --keychain: {by_keychain}\nsearch list:\n{}\nidentities:\n{}",
            report(&["list-keychains", "-d", "user"]),
            report(&["find-identity", "-p", "codesigning"]),
        );
        let _ = Command::new(SECURITY).arg("delete-keychain").arg(&first.keychain).output();
        let _ = std::fs::remove_dir_all(&dir);

        assert!(by_hash.starts_with("exit status: 0"), "{context}");
        assert!(details.contains(&format!("Authority={NAME}")), "{details}\n{context}");
    }
}
