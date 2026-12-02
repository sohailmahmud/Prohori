# Accessibility Review

**Date:** 2026-11-30 · **Platform verified:** Linux (Flutter widget tests; no screen reader run)

## Method
`apps/desktop/test/accessibility_test.dart` runs on every page (Overview, Applications,
Explorer, Cleanup Center with an open review, Quarantine, Insights, Automation, Settings),
populated with data, in **both dark and light themes**, against Flutter's built-in checks:
- `labeledTapTargetGuideline`: every tappable element has a semantic label.
- `textContrastGuideline`: WCAG AA text contrast (4.5:1 for normal text, 3:1 for large text).

A keyboard-only test reaches a page with Tab, opens it with Enter, then reaches and activates
**Review cleanup**, all without a pointer.

Chart and palette accessibility (Insights) follows the dataviz method: a validated palette
(colorblind and normal-vision separation, lightness, chroma, contrast) in both themes, a
legend that carries values, a table view, and hover values (ADR-0015).

## Findings fixed

| # | Finding | Fix |
|---|---|---|
| A-1 | Cleanup Center selection checkboxes had no accessible name (a screen reader would announce only "checkbox") | `semanticLabel: "Select <item> for cleanup"` |
| A-2 | Destructive buttons ("Move to quarantine…", "Delete permanently", the confirmations) had 3.35:1 (dark) / 3.91:1 (light) text contrast | New fill `#CD2B31` with white text: 5.27:1. Light-theme error text uses the same red (5.27:1 on white) |
| A-3 | Classification chips coloured their text with the series colour | Theme text colour plus a coloured dot (Phase 5) |
| A-4 | macOS redesign (ADR-0016): Apple's secondary label colour is below 4.5:1 on several backgrounds | Darker in light mode (`#636366`), lighter in dark (`#A1A1A6`); every pairing computed |
| A-5 | Sidebar group heading "Cleanup" repeated the row label, giving ambiguous screen-reader output | Heading renamed "Reclaim Space" |
| A-6 | Unselected Explorer tab text on the segmented track was 4.41:1 in dark mode | All segments use the label colour; the raised segment marks the selection |

## Known limits
- No manual screen-reader pass (Orca, VoiceOver, Narrator); none is available in this environment.
- Flutter's guideline checks are automated heuristics, not a full WCAG audit.
- Focus order follows widget order (sidebar, then the page's toolbar and content). Section
  shortcuts (Ctrl/⌘ 1–7, Ctrl/⌘ ,) are tested in `test/shortcuts_test.dart`.
