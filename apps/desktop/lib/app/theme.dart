import 'package:material_ui/material_ui.dart';

/// Prohori visual language: neutral charcoal surfaces, a restrained teal
/// accent, and a distinct colour reserved for destructive actions.
abstract final class ProhoriColors {
  static const accent = Color(0xFF3FB6A8);
  static const destructive = Color(0xFFE5484D);
  static const warning = Color(0xFFE0A13A);
}

ThemeData _base(ColorScheme scheme) {
  final text = Typography.material2021(platform: TargetPlatform.linux)
      .englishLike
      .merge(
        scheme.brightness == Brightness.dark
            ? Typography.material2021().white
            : Typography.material2021().black,
      );
  return ThemeData(
    colorScheme: scheme,
    useMaterial3: true,
    visualDensity: VisualDensity.compact,
    scaffoldBackgroundColor: scheme.surface,
    textTheme: text,
    cardTheme: CardThemeData(
      elevation: 0,
      color: scheme.surfaceContainer,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(8),
        side: BorderSide(color: scheme.outlineVariant),
      ),
    ),
    dividerTheme: DividerThemeData(color: scheme.outlineVariant, space: 1),
    navigationRailTheme: NavigationRailThemeData(
      backgroundColor: scheme.surfaceContainerLow,
      indicatorColor: scheme.primaryContainer,
      labelType: NavigationRailLabelType.all,
    ),
    tooltipTheme: const TooltipThemeData(
      waitDuration: Duration(milliseconds: 400),
    ),
  );
}

ThemeData darkTheme() => _base(
  ColorScheme.fromSeed(
    seedColor: ProhoriColors.accent,
    brightness: Brightness.dark,
    dynamicSchemeVariant: DynamicSchemeVariant.neutral,
  ).copyWith(
    primary: ProhoriColors.accent,
    error: ProhoriColors.destructive,
    surface: const Color(0xFF16181B),
    surfaceContainerLow: const Color(0xFF1B1E22),
    surfaceContainer: const Color(0xFF1F2327),
    surfaceContainerHigh: const Color(0xFF262A2F),
  ),
);

ThemeData lightTheme() => _base(
  ColorScheme.fromSeed(
    seedColor: ProhoriColors.accent,
    brightness: Brightness.light,
    dynamicSchemeVariant: DynamicSchemeVariant.neutral,
  ).copyWith(error: ProhoriColors.destructive),
);
