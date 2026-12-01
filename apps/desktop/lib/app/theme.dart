import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

/// Prohori's design language follows Apple's Human Interface Guidelines for
/// macOS: a source-list sidebar, large titles, grouped content on rounded
/// cards with hairline separators, 13-point body text, push buttons and
/// segmented controls, and no ink ripples. See ADR-0016.
///
/// Colours are semantic tokens in the spirit of AppKit's `labelColor`,
/// `secondaryLabelColor`, `separatorColor` and grouped backgrounds. Values are
/// tuned so every text pairing meets WCAG AA (4.5:1); Apple's own secondary
/// label colour does not, so ours is darker (light) or lighter (dark).
abstract final class ProhoriColors {
  /// Brand teal on dark surfaces (5.6:1 on cards).
  static const accent = Color(0xFF3FB6A8);

  /// The same teal, deepened for light surfaces: 5.47:1 with white text and
  /// 4.9:1 on the grouped background (WCAG AA). [accent] is 2.4:1 there.
  static const accentOnLight = Color(0xFF0F766E);
  static const accentContainerLight = Color(0xFFD3EEEA);
  static const onAccentContainerLight = Color(0xFF00413A);

  /// Error text on dark surfaces (4.8:1 on cards).
  static const destructive = Color(0xFFFF6369);

  /// Error text on light surfaces, and the fill of destructive buttons in both
  /// themes: 5.27:1 with white text (WCAG AA).
  static const destructiveStrong = Color(0xFFCD2B31);
  static const onDestructive = Color(0xFFFFFFFF);
  static const warning = Color(0xFFE0A13A);

  /// Sidebar selection, filled with the accent as in System Settings: white
  /// text is 5.47:1 (light) and 4.77:1 (dark).
  static const sidebarSelectionLight = Color(0xFF0F766E);
  static const sidebarSelectionDark = Color(0xFF1E8075);

  /// Alternating table rows (macOS `alternatingContentBackgroundColors`).
  static const stripeLight = Color(0xFFF5F5F8);
  static const stripeDark = Color(0xFF323235);
}

/// HIG-style semantic tokens for one appearance.
class _Tokens {
  const _Tokens({
    required this.brightness,
    required this.background,
    required this.sidebar,
    required this.card,
    required this.raised,
    required this.control,
    required this.separator,
    required this.border,
    required this.label,
    required this.secondaryLabel,
    required this.accent,
    required this.onAccent,
    required this.selection,
    required this.onSelection,
    required this.error,
  });

  final Brightness brightness;
  final Color background; // window / grouped background
  final Color sidebar; // source list
  final Color card; // grouped content boxes
  final Color raised; // selected segment, secondary push button
  final Color control; // segmented-control track, progress track
  final Color separator; // hairlines between rows
  final Color border; // control outlines
  final Color label;
  final Color secondaryLabel;
  final Color accent;
  final Color onAccent;
  final Color selection; // sidebar selection, accent tint
  final Color onSelection;
  final Color error;
}

const _light = _Tokens(
  brightness: Brightness.light,
  background: Color(0xFFF5F5F7),
  sidebar: Color(0xFFEDEDF1),
  card: Color(0xFFFFFFFF),
  raised: Color(0xFFFFFFFF),
  control: Color(0xFFE4E4E9),
  separator: Color(0xFFDCDCE0),
  border: Color(0xFFC9C9CE),
  label: Color(0xFF1D1D1F),
  secondaryLabel: Color(0xFF636366),
  accent: ProhoriColors.accentOnLight,
  onAccent: Color(0xFFFFFFFF),
  selection: ProhoriColors.accentContainerLight,
  onSelection: ProhoriColors.onAccentContainerLight,
  error: ProhoriColors.destructiveStrong,
);

const _dark = _Tokens(
  brightness: Brightness.dark,
  background: Color(0xFF1C1C1E),
  sidebar: Color(0xFF252527),
  card: Color(0xFF2C2C2E),
  raised: Color(0xFF48484A),
  control: Color(0xFF3A3A3C),
  separator: Color(0xFF3A3A3C),
  border: Color(0xFF545458),
  label: Color(0xFFF5F5F7),
  secondaryLabel: Color(0xFFA1A1A6),
  accent: ProhoriColors.accent,
  onAccent: Color(0xFF0B2F2B),
  selection: Color(0xFF1F4A45),
  onSelection: Color(0xFFE6F7F4),
  error: ProhoriColors.destructive,
);

/// The real San Francisco font on Apple platforms (the system default), Inter
/// elsewhere: SF Pro's licence only permits Apple platforms, and Inter is the
/// closest open-licensed match (bundled under the SIL OFL 1.1).
String? get _fontFamily => switch (defaultTargetPlatform) {
  TargetPlatform.macOS || TargetPlatform.iOS => null,
  _ => 'Inter',
};

/// macOS text styles (Large Title 26, Title 1 22, Title 2 17, Title 3 15,
/// Headline 13 semibold, Body 13, Callout 12, Subheadline 11, Caption 10),
/// mapped onto Material's slots so existing widgets pick them up.
TextTheme _textTheme(Color label) {
  TextStyle s(double size, FontWeight w, double height, [double ls = 0]) =>
      TextStyle(
        fontFamily: _fontFamily,
        fontSize: size,
        fontWeight: w,
        height: height,
        letterSpacing: ls,
        color: label,
      );
  return TextTheme(
    displayLarge: s(34, FontWeight.w700, 1.2, 0.2),
    displayMedium: s(30, FontWeight.w700, 1.2),
    displaySmall: s(28, FontWeight.w700, 1.2),
    headlineLarge: s(28, FontWeight.w700, 1.2),
    headlineMedium: s(26, FontWeight.w700, 1.23, -0.2), // Large Title
    headlineSmall: s(22, FontWeight.w700, 1.27, -0.2), // Title 1
    titleLarge: s(17, FontWeight.w600, 1.3, -0.2), // Title 2
    titleMedium: s(15, FontWeight.w600, 1.33, -0.1), // Title 3
    titleSmall: s(13, FontWeight.w600, 1.38), // Headline
    bodyLarge: s(13, FontWeight.w400, 1.38), // Body
    bodyMedium: s(13, FontWeight.w400, 1.38), // Body
    bodySmall: s(11, FontWeight.w400, 1.36, 0.05), // Subheadline
    labelLarge: s(13, FontWeight.w500, 1.2), // push button
    labelMedium: s(12, FontWeight.w500, 1.3), // Callout
    labelSmall: s(11, FontWeight.w500, 1.3, 0.05),
  );
}

/// Style for buttons that start a destructive or file-moving action.
ButtonStyle destructiveButtonStyle() => FilledButton.styleFrom(
  backgroundColor: ProhoriColors.destructiveStrong,
  foregroundColor: ProhoriColors.onDestructive,
);

ThemeData _build(_Tokens k) {
  final dark = k.brightness == Brightness.dark;
  final scheme =
      ColorScheme.fromSeed(
        seedColor: ProhoriColors.accent,
        brightness: k.brightness,
        dynamicSchemeVariant: DynamicSchemeVariant.neutral,
      ).copyWith(
        primary: k.accent,
        onPrimary: k.onAccent,
        primaryContainer: k.selection,
        onPrimaryContainer: k.onSelection,
        error: k.error,
        surface: k.background,
        onSurface: k.label,
        onSurfaceVariant: k.secondaryLabel,
        surfaceContainerLowest: k.card,
        surfaceContainerLow: k.sidebar,
        surfaceContainer: k.card,
        surfaceContainerHigh: k.control,
        surfaceContainerHighest: k.raised,
        outline: k.border,
        outlineVariant: k.separator,
      );
  final text = _textTheme(k.label);
  const radius = BorderRadius.all(Radius.circular(7));
  const buttonSize = Size(0, 30);
  const buttonPadding = EdgeInsets.symmetric(horizontal: 14);
  final hover = k.label.withValues(alpha: dark ? 0.08 : 0.05);
  final pressed = k.label.withValues(alpha: dark ? 0.14 : 0.10);
  final focusRing = BorderSide(color: k.accent, width: 2);

  WidgetStateProperty<Color?> overlay() => WidgetStateProperty.resolveWith(
    (s) => s.contains(WidgetState.pressed)
        ? pressed
        : s.contains(WidgetState.hovered)
        ? hover
        : null,
  );
  WidgetStateProperty<BorderSide?> focusable(BorderSide normal) =>
      WidgetStateProperty.resolveWith(
        (s) => s.contains(WidgetState.focused) ? focusRing : normal,
      );

  return ThemeData(
    colorScheme: scheme,
    brightness: k.brightness,
    useMaterial3: true,
    fontFamily: _fontFamily,
    visualDensity: VisualDensity.compact,
    scaffoldBackgroundColor: k.background,
    canvasColor: k.background,
    textTheme: text,
    // macOS controls do not ripple; feedback is a quiet hover/press tint.
    splashFactory: NoSplash.splashFactory,
    hoverColor: hover,
    highlightColor: pressed,
    focusColor: k.accent.withValues(alpha: 0.22),
    dividerColor: k.separator,
    cardTheme: CardThemeData(
      elevation: 0,
      color: k.card,
      margin: EdgeInsets.zero,
      clipBehavior: Clip.antiAlias,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(10),
        side: BorderSide(color: k.separator, width: 0.5),
      ),
    ),
    dividerTheme: DividerThemeData(
      color: k.separator,
      space: 1,
      thickness: 0.5,
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: ButtonStyle(
        visualDensity: VisualDensity.standard,
        minimumSize: const WidgetStatePropertyAll(buttonSize),
        padding: const WidgetStatePropertyAll(buttonPadding),
        elevation: const WidgetStatePropertyAll(0),
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: radius),
        ),
        side: focusable(BorderSide.none),
        textStyle: WidgetStatePropertyAll(text.labelLarge),
        iconSize: const WidgetStatePropertyAll(15),
        overlayColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.pressed)
              ? Colors.black.withValues(alpha: 0.14)
              : s.contains(WidgetState.hovered)
              ? Colors.black.withValues(alpha: 0.06)
              : null,
        ),
      ),
    ),
    // Secondary push button: neutral fill, label-coloured text.
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: ButtonStyle(
        visualDensity: VisualDensity.standard,
        minimumSize: const WidgetStatePropertyAll(buttonSize),
        padding: const WidgetStatePropertyAll(buttonPadding),
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: radius),
        ),
        backgroundColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.disabled)
              ? k.raised.withValues(alpha: 0.5)
              : k.raised,
        ),
        foregroundColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.disabled)
              ? k.label.withValues(alpha: 0.38)
              : k.label,
        ),
        iconColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.disabled)
              ? k.label.withValues(alpha: 0.38)
              : k.label,
        ),
        side: focusable(
          BorderSide(color: dark ? Colors.transparent : k.border, width: 0.5),
        ),
        textStyle: WidgetStatePropertyAll(text.labelLarge),
        iconSize: const WidgetStatePropertyAll(15),
        overlayColor: overlay(),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: ButtonStyle(
        visualDensity: VisualDensity.standard,
        minimumSize: const WidgetStatePropertyAll(Size(0, 28)),
        padding: const WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: 10),
        ),
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: radius),
        ),
        side: focusable(BorderSide.none),
        textStyle: WidgetStatePropertyAll(text.labelLarge),
        iconSize: const WidgetStatePropertyAll(15),
        overlayColor: overlay(),
      ),
    ),
    iconButtonTheme: IconButtonThemeData(
      style: ButtonStyle(
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: radius),
        ),
        iconSize: const WidgetStatePropertyAll(17),
        foregroundColor: WidgetStatePropertyAll(k.secondaryLabel),
        overlayColor: overlay(),
      ),
    ),
    // Segmented control: a recessed track with a raised selected segment.
    segmentedButtonTheme: SegmentedButtonThemeData(
      style: ButtonStyle(
        visualDensity: VisualDensity.standard,
        minimumSize: const WidgetStatePropertyAll(Size(0, 28)),
        padding: const WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: 14),
        ),
        shape: const WidgetStatePropertyAll(
          RoundedRectangleBorder(borderRadius: radius),
        ),
        side: focusable(BorderSide(color: k.control, width: 2)),
        backgroundColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.selected) ? k.raised : k.control,
        ),
        foregroundColor: WidgetStatePropertyAll(k.label),
        textStyle: WidgetStatePropertyAll(text.labelLarge),
        overlayColor: overlay(),
      ),
    ),
    checkboxTheme: CheckboxThemeData(
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(4)),
      ),
      side: WidgetStateBorderSide.resolveWith(
        (s) => s.contains(WidgetState.selected)
            ? BorderSide.none
            : BorderSide(color: k.border, width: 1),
      ),
      fillColor: WidgetStateProperty.resolveWith(
        (s) => s.contains(WidgetState.selected)
            ? (s.contains(WidgetState.disabled)
                  ? k.accent.withValues(alpha: 0.4)
                  : k.accent)
            : k.card,
      ),
      checkColor: WidgetStatePropertyAll(k.onAccent),
      overlayColor: overlay(),
      splashRadius: 14,
    ),
    radioTheme: RadioThemeData(
      fillColor: WidgetStateProperty.resolveWith(
        (s) => s.contains(WidgetState.selected) ? k.accent : k.border,
      ),
      overlayColor: overlay(),
    ),
    listTileTheme: ListTileThemeData(
      dense: true,
      contentPadding: const EdgeInsets.symmetric(horizontal: 14),
      minVerticalPadding: 8,
      horizontalTitleGap: 10,
      titleTextStyle: text.bodyLarge,
      subtitleTextStyle: text.bodySmall?.copyWith(color: k.secondaryLabel),
      iconColor: k.secondaryLabel,
      selectedColor: k.label,
      selectedTileColor: k.selection,
    ),
    expansionTileTheme: ExpansionTileThemeData(
      shape: const Border(),
      collapsedShape: const Border(),
      tilePadding: const EdgeInsets.symmetric(horizontal: 14),
      iconColor: k.secondaryLabel,
      collapsedIconColor: k.secondaryLabel,
      textColor: k.label,
      collapsedTextColor: k.label,
    ),
    dataTableTheme: DataTableThemeData(
      headingTextStyle: text.labelMedium?.copyWith(color: k.secondaryLabel),
      dataTextStyle: text.bodyMedium?.copyWith(
        fontFeatures: const [FontFeature.tabularFigures()],
      ),
      headingRowHeight: 32,
      dataRowMinHeight: 32,
      dataRowMaxHeight: 40,
      horizontalMargin: 14,
      columnSpacing: 24,
      dividerThickness: 0.5,
    ),
    // Tabs render as a segmented control (HIG: use segmented controls to
    // switch views), not Material's underline tabs.
    tabBarTheme: TabBarThemeData(
      indicator: BoxDecoration(
        color: k.raised,
        borderRadius: const BorderRadius.all(Radius.circular(6)),
        border: Border.all(color: k.separator, width: 0.5),
      ),
      indicatorSize: TabBarIndicatorSize.tab,
      dividerHeight: 0,
      labelColor: k.label,
      // Every segment uses the label colour; the raised segment marks the
      // selection (secondary label on the track is 4.41:1 in dark mode).
      unselectedLabelColor: k.label,
      labelStyle: text.labelLarge?.copyWith(fontWeight: FontWeight.w600),
      unselectedLabelStyle: text.labelLarge,
      overlayColor: overlay(),
      splashFactory: NoSplash.splashFactory,
    ),
    // Dialogs are presented as sheets attached to the top of the window.
    dialogTheme: DialogThemeData(
      alignment: Alignment.topCenter,
      insetPadding: const EdgeInsets.fromLTRB(40, 10, 40, 24),
      backgroundColor: dark ? const Color(0xFF323234) : k.card,
      surfaceTintColor: Colors.transparent,
      elevation: 24,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: BorderSide(color: k.separator, width: 0.5),
      ),
      titleTextStyle: text.titleMedium,
      contentTextStyle: text.bodyMedium,
      actionsPadding: const EdgeInsets.fromLTRB(20, 0, 20, 18),
    ),
    tooltipTheme: TooltipThemeData(
      waitDuration: const Duration(milliseconds: 500),
      decoration: BoxDecoration(
        color: dark ? const Color(0xFF3A3A3C) : const Color(0xFF2C2C2E),
        borderRadius: BorderRadius.circular(6),
      ),
      textStyle: text.bodySmall?.copyWith(color: const Color(0xFFF5F5F7)),
    ),
    snackBarTheme: SnackBarThemeData(
      behavior: SnackBarBehavior.floating,
      elevation: 8,
      backgroundColor: dark ? const Color(0xFF3A3A3C) : const Color(0xFF2C2C2E),
      contentTextStyle: text.bodyMedium?.copyWith(
        color: const Color(0xFFF5F5F7),
      ),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
    ),
    progressIndicatorTheme: ProgressIndicatorThemeData(
      color: k.accent,
      linearTrackColor: k.control,
      circularTrackColor: Colors.transparent,
      linearMinHeight: 4,
    ),
    inputDecorationTheme: InputDecorationTheme(
      isDense: true,
      filled: true,
      fillColor: k.card,
      contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 9),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(6),
        borderSide: BorderSide(color: k.border, width: 0.5),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(6),
        borderSide: BorderSide(color: k.border, width: 0.5),
      ),
      focusedBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(6),
        borderSide: focusRing,
      ),
    ),
    scrollbarTheme: ScrollbarThemeData(
      thickness: const WidgetStatePropertyAll(7),
      radius: const Radius.circular(4),
      thumbColor: WidgetStatePropertyAll(k.label.withValues(alpha: 0.3)),
    ),
  );
}

ThemeData darkTheme() => _build(_dark);

ThemeData lightTheme() => _build(_light);
