# ADR-0016: Apple HIG design language

**Status:** Accepted · 2026-12-01

## Context
The first UI used Material 3 defaults: a navigation rail, ink ripples, Material buttons and
underline tabs. The product owner asked for a redesign that follows Apple's Human Interface
Guidelines (macOS). Prohori stays one Flutter codebase for Linux, macOS and Windows.

## Decision
Keep Material widgets for behaviour and accessibility, and restyle them through the theme
(`apps/desktop/lib/app/theme.dart`) and a few shared widgets to follow macOS conventions:

| HIG element | Implementation |
|---|---|
| Source-list sidebar with section headings, accent-tinted glyphs, Settings at the bottom | `_Sidebar` in `lib/app/shell.dart` (groups: Storage, Reclaim Space, History) |
| SF Symbols | `CupertinoIcons` (from `cupertino_ui`) everywhere; no Material icons remain |
| Large Title page headers | `PageHeader` (26 pt bold) in `lib/core/widgets/common.dart` |
| macOS text styles (Body 13, Title 3 15, Title 2 17, Title 1 22, Subheadline 11) | `_textTheme` mapped onto Material's slots |
| San Francisco font | System font on macOS/iOS. Elsewhere **Inter** (SIL OFL 1.1, `assets/fonts/inter/`), because SF Pro's licence only permits Apple platforms |
| Grouped content on rounded cards with inset hairline separators | `CardThemeData` (10 pt radius, 0.5 px border), `separated()` helper |
| Push buttons, segmented controls (also replacing tabs) | Button, `SegmentedButton` and `TabBar` themes: 7 pt radius, 28–30 pt height, raised selected segment, no check mark |
| No ripples; quiet hover/press tints; accent focus ring | `NoSplash`, overlay colours, 2 pt accent focus border |
| Semantic colours (label, secondary label, separator, grouped backgrounds) | `_Tokens` for light and dark |
| Follow the system appearance by default | `ThemeMode.system` (was dark) |
| Settings as label/value form rows | `settings_page.dart` |

The teal brand accent is kept as the app accent colour, as HIG allows.

## Accessibility
Apple's own secondary label colour is below WCAG AA on several backgrounds, so ours is darker
in light mode (`#636366`) and lighter in dark mode (`#A1A1A6`). Every text pairing used was
checked numerically (≥ 4.5:1), and `test/accessibility_test.dart` checks text contrast and
labelled tap targets on every page in both appearances. A sidebar group heading that repeated
a row label ("Cleanup") was renamed to avoid ambiguous screen-reader output.

## Consequences
- The app looks like a macOS app on every platform, including Linux and Windows. That is the
  owner's choice; it does not follow Windows (Fluent) or GNOME conventions.
- Material remains the widget layer, so behaviour (focus, keyboard, semantics) is unchanged
  and tests did not need rewriting.
- The window title bar is the platform's own; Prohori does not imitate macOS window controls.
- Verified on Linux only (screenshots under Xvfb, widget and accessibility tests). The macOS
  system font path has not been run on a Mac.
