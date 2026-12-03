Nativy — Product & Design Specification

Project: Nativy
Document: DESIGN.md
Status: Initial design direction
Technology: Tauri, Rust, Vite, TypeScript

1. Product Overview
What is Nativy?

Nativy is a lightweight, open-source desktop application that transforms websites into standalone desktop applications.

It allows users to take their favorite web applications and turn them into dedicated desktop experiences without having to build an application from scratch.

Nativy focuses on simplicity, performance, and a polished native desktop experience.

The product should feel like a carefully crafted desktop utility rather than a traditional web application or developer dashboard.

Product philosophy
Simplicity over complexity.
Native experience over browser-like interfaces.
Functionality without unnecessary visual noise.
Performance without sacrificing usability.
Thoughtful details over excessive decoration.
Brand tagline

From web to native.

Alternative supporting statement:

"Your favorite websites, at home on your desktop."

2. Brand Identity
Brand personality

Nativy should communicate:

Modernity
Simplicity
Precision
Reliability
Craftsmanship
Technical sophistication

The brand should feel approachable but professional.

Avoid making Nativy look overly playful, futuristic, corporate, or generic.

Visual inspiration

The visual direction should take inspiration from:

Linear: typography, spacing, restrained visual language.
Raycast: native desktop feel and polished interactions.
Tauri: lightweight, technical identity.
Vite: modern developer-oriented branding.

These are design references, not templates to reproduce.

Nativy must have its own visual identity.

3. Logo & Brand Mark
Main concept: Folded N + Native Windows

The Nativy logo should combine two visual concepts:

A folded geometric letter N.
Two overlapping application-window shapes.

The result should communicate the transformation of a website into a standalone desktop application.

Symbol construction

The symbol should be built around a recognizable uppercase N.

Its geometry should incorporate subtle overlapping or folded surfaces, creating the impression of two connected application windows.

The symbol should:

Be recognizable without the wordmark.
Have a strong silhouette.
Work at small sizes.
Remain visually balanced.
Avoid excessive detail.
Look equally good on light and dark backgrounds.

The folded element should feel intentional and architectural, not like a generic 3D ribbon.

The overlapping-window reference should be subtle. Avoid drawing literal browser windows with address bars or traffic-light controls.

Logo variations

Create the following variants:

Primary logo: symbol + lowercase nativy wordmark.
Symbol-only logo: folded geometric N.
Light logo: dark graphite wordmark and ember symbol.
Dark logo: white wordmark and ember symbol.
Monochrome logo: single-color version.
Application icon: symbol optimized for macOS, Windows and Linux.
Wordmark

Use a custom-feeling lowercase wordmark:

nativy

Typography should be geometric, clean and contemporary.

Avoid excessive letter spacing or overly rounded typography.

The wordmark should complement the geometric symbol rather than compete with it.

Logo restrictions

Avoid:

Generic lowercase N icons.
Simple text-only logos.
Excessive gradients.
Purple or violet.
Generic glowing effects.
Literal browser icons.
Complicated 3D illustrations.
Thin lines that disappear at small sizes.
4. Color System
Primary palette: Ember & Graphite

The brand uses warm orange against neutral graphite.

Orange provides brand recognition while graphite provides a sophisticated technical foundation.

The application should remain predominantly neutral.

Core colors
Token	Hex	Usage
Ember	#F97316	Brand accent
Ember Hover	#EA580C	Hover states
Ember Soft	#FFF0E5	Subtle highlights
Graphite	#292524	Primary dark surface
Carbon	#171717	Dark backgrounds
Stone	#A8A29E	Secondary text
Ivory	#FAFAF9	Light background
White	#FFFFFF	Cards and surfaces
Supporting colors
Token	Hex	Usage
Grey 50	#FAFAFA	Lightest surface
Grey 100	#F5F5F5	Secondary surface
Grey 200	#E5E5E5	Borders
Grey 300	#D4D4D4	Disabled elements
Grey 500	#737373	Muted text
Grey 700	#404040	Strong secondary text
Grey 900	#171717	Primary dark text
Semantic colors

Use conventional semantic colors sparingly:

Success: #16A34A
Warning: #D97706
Error: #DC2626
Information: #3B82F6

Semantic colors must not compete with the Ember brand color.

Color distribution

The orange accent should be used deliberately.

Recommended distribution:

75–85% neutral surfaces and backgrounds.
10–20% typography, borders and secondary elements.
5% or less brand accent.

This is a visual guideline, not a strict mathematical requirement.

Orange should primarily appear in:

Primary buttons.
Active navigation indicators.
Selected states.
Important interactive controls.
Brand logo.
Small decorative details.

Do not use orange as the background for large application sections.

5. Typography
Primary typeface

Use Geist as the primary typeface.

Geist provides a modern, technical appearance while remaining highly readable.

Recommended alternatives:

Inter
SF Pro Display (where appropriate)
System UI
Typography hierarchy
Element	Style
Main page heading	28–32px, semibold
Section heading	18–22px, semibold
Card heading	14–16px, medium
Body text	14px, regular
Secondary text	12–13px
Labels	11–12px, medium
Code	Geist Mono

Typography should be restrained and consistent.

Avoid oversized marketing-style headings inside the actual desktop application.

Use generous line height and clear visual hierarchy.

6. General UI Design Language
Overall aesthetic

The interface should feel:

Minimalist.
Native.
Calm.
Precise.
Lightweight.
Premium.

The design should use whitespace, subtle borders, careful alignment and restrained shadows.

Avoid excessive cards, gradients, colorful backgrounds and decorative elements.

Shapes and corners

Use consistent corner radii:

Element	Radius
Main windows and large panels	12–16px
Cards	10–12px
Buttons	7–9px
Inputs	7–9px
Small badges	5–6px
Application icons	9–12px

Avoid excessive pill-shaped controls.

Borders

Prefer subtle borders over shadows.

Light mode:

Primary border: #E5E5E5
Secondary border: #F0F0F0

Dark mode:

Primary border: #303030
Secondary border: #262626
Shadows

Use shadows sparingly.

Only use them when they provide meaningful depth, such as floating menus, popovers and dialogs.

Avoid large, dramatic shadows.

7. Light & Dark Themes

Nativy should support both light and dark themes.

Both themes must receive equal design attention.

Light theme
Main background: #FAFAF9
Primary surface: #FFFFFF
Secondary surface: #F5F5F5
Primary text: #171717
Secondary text: #737373
Borders: #E5E5E5
Accent: #F97316
Dark theme
Main background: #171717
Primary surface: #202020
Secondary surface: #262626
Primary text: #FAFAF9
Secondary text: #A3A3A3
Borders: #303030
Accent: #F97316

Dark mode should not simply invert light mode.

Use subtle differences between surface levels to establish hierarchy.

Avoid pure black backgrounds throughout the entire interface.

8. Application Layout
Main application window

The application should feel like a native desktop utility.

Avoid a traditional website layout with a large navbar and full-width content sections.

The main window should use a compact, well-structured layout.

Suggested structure:

A compact sidebar or navigation rail.
A main content area.
Contextual actions in the header.
Dialogs for creation and configuration.
Native-feeling menus and interactions.

Do not introduce unnecessary navigation complexity.

Sidebar

The sidebar should be compact and unobtrusive.

Potential navigation:

Applications
Create application
Settings
About Nativy

Use simple, consistent line icons.

Active navigation should use a subtle background and an Ember-colored indicator.

Avoid large colorful navigation buttons.

Main content area

The main area should focus on the user's applications.

Applications should be presented in a clean list or grid.

Each application entry should display:

Application icon.
Application name.
Website URL.
Status.
Contextual actions.

Keep the information density moderate.

Avoid unnecessarily large application cards.

9. Core Application Experience
Applications overview

This is the primary screen of Nativy.

It should allow users to see and manage their created desktop applications.

The interface should include:

A clear page heading.
A prominent but restrained "New application" action.
A list or grid of existing applications.
Empty state when no applications exist.
Search or filtering when useful.

The empty state should be welcoming but minimal.

Suggested copy:

"Your desktop starts here."

"Create your first application by entering a website URL."

Create application

The creation flow should be simple and focused.

Suggested fields:

Website URL.
Application name.
Application icon.
Optional customization settings.

Do not overwhelm users with configuration options immediately.

Use progressive disclosure for advanced options.

Primary action:

"Create application"

Application details

Allow users to manage individual applications.

Potential functionality:

Launch application.
Edit application name.
Change icon.
Update website URL.
Configure window behavior.
Remove application.

Destructive actions should require confirmation.

10. Components

Build a consistent component system.

Recommended components:

Button
IconButton
Input
Textarea
Select
Checkbox
Switch
Dialog
DropdownMenu
Tooltip
Badge
Card
ApplicationItem
ApplicationGrid
Sidebar
NavigationItem
EmptyState
Toast
SettingsSection
Buttons

Primary buttons should use Ember orange.

Secondary buttons should use neutral surfaces.

Ghost buttons should have no visible background until hovered.

Button sizes:

Small: 30–32px.
Default: 36–40px.
Large: 44px.

Buttons should have clear hover, active, focus and disabled states.

Inputs

Inputs should be clean and unobtrusive.

Use:

Neutral background.
Subtle border.
Clear focus indication.
Consistent internal spacing.
Helpful placeholder text.

Focus states can use a subtle Ember outline or ring.

Icons

Use Lucide icons.

Prefer simple outline icons with consistent stroke widths.

Avoid mixing different icon styles.

11. Motion & Interactions

Animations should feel subtle and purposeful.

Recommended timings:

Interaction	Duration
Hover	120ms
Button feedback	100ms
Dropdown	140ms
Dialog	180ms
Page transition	180–220ms

Use subtle opacity and transform transitions.

Avoid:

Bouncy animations.
Excessive spring effects.
Large transitions.
Constant movement.
Decorative animations.

Respect reduced-motion preferences.

12. Desktop Experience

Nativy is a desktop-first application.

The application must respect the platform it runs on.

Platform integration

Where supported, use native platform capabilities for:

Window management.
System menus.
Notifications.
Application icons.
File dialogs.
System tray integration.
Keyboard shortcuts.

Do not recreate native functionality unnecessarily.

Window behavior

Use sensible default window dimensions.

The interface should adapt to smaller windows without breaking.

Avoid hardcoded layouts that only work at one resolution.

Keyboard interaction

Support useful keyboard shortcuts where appropriate.

All interactive elements should be keyboard accessible.

12.1 Cross-Platform Development & Testing Strategy

Nativy must support Windows, macOS and Linux.

Development is primarily performed on Windows. Developers must not be expected to own or have access to physical machines running all supported operating systems.

Development environment
Windows is the primary development and testing environment.
Development workflows must work reliably on Windows.
Avoid requiring macOS or Linux for everyday development.
Keep platform-specific code isolated and maintainable.
Automated platform testing

Use GitHub Actions to build and verify Nativy across all supported platforms.

CI should include:

Platform	CI runner
Windows	windows-latest
macOS	macos-latest
Linux	ubuntu-latest

Automated workflows should:

Install required dependencies.
Build the frontend.
Compile the Rust backend.
Build the Tauri application.
Detect compilation and packaging errors.
Run automated tests where available.
Verify platform-specific configuration.
Local development testing

The developer is responsible for thoroughly testing functionality on Windows.

macOS and Linux compatibility should be verified through automated CI builds and tests.

When a platform-specific issue cannot be reproduced or verified automatically, document it rather than claiming it has been tested.

Release requirements

Before publishing a release:

All three platform builds must succeed.
Automated tests must pass.
Platform-specific packaging must be validated.
Known platform limitations must be documented.

A successful CI build is not equivalent to complete runtime verification, but it provides a baseline for cross-platform compatibility.

Cross-platform support remains a core product requirement.

13. Technical Design Principles

The frontend should use:

Tauri.
Vite.
TypeScript.
React, if selected for the existing project.
A reusable component architecture.
CSS variables or design tokens.

The backend should use Rust through Tauri commands.

Architecture principles
Keep UI components independent.
Separate application state from presentation.
Centralize design tokens.
Avoid duplicated styling.
Use typed interfaces.
Keep Tauri commands organized.
Handle errors explicitly.
Keep application configuration maintainable.
Styling

All colors, typography, spacing and radii should be defined through reusable design tokens.

Avoid scattering hardcoded color values throughout the codebase.

Use semantic tokens such as:

--color-background
--color-foreground
--color-surface
--color-border
--color-primary
--color-muted
--radius-md
--spacing-md

Support theme switching through these tokens.

14. Accessibility

The interface should meet modern accessibility expectations.

Requirements:

Sufficient color contrast.
Visible keyboard focus.
Proper labels for form controls.
Accessible dialogs.
Keyboard navigation.
Meaningful icon labels.
Reduced-motion support.
Clear error messages.

Do not rely exclusively on color to communicate application status.

15. What to Avoid

The following design directions are explicitly discouraged:

Purple or violet as primary branding.
Excessive orange backgrounds.
Generic AI-generated SaaS dashboard aesthetics.
Overly colorful gradients.
Glassmorphism everywhere.
Excessive rounded cards.
Large decorative illustrations.
Huge marketing-style headings inside the application.
Excessive shadows.
Unnecessary animations.
Cluttered navigation.
Browser-like interfaces inside Nativy's own management UI.
Inconsistent icon styles.

Nativy should feel like a carefully designed desktop product, not a generic web admin panel.

16. Design Success Criteria

The design is successful when:

The Nativy logo is recognizable without its wordmark.
The Ember & Graphite identity feels distinctive but restrained.
The application feels native and polished.
Light and dark themes are equally refined.
The main interface is immediately understandable.
Creating an application feels straightforward.
Every component follows the same design language.
The interface feels lightweight rather than visually overwhelming.
17. Final Design Direction

The definitive visual direction for Nativy is:

Minimalist desktop software with a distinctive Ember & Graphite identity.

Think Linear's restraint, Raycast's desktop polish and Tauri's technical character, combined with an original geometric logo.

The brand should be recognizable through its orange folded-N symbol.

The application itself should remain predominantly neutral, with subtle orange accents reserved for important interactions.

Every design decision should reinforce one central idea:

Nativy makes turning websites into desktop applications feel effortless.

Build a product that feels native, thoughtful, lightweight and beautifully simple.