import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../data/engine.dart';
import '../features/explorer/storage_explorer_page.dart';
import 'shell.dart';
import 'theme.dart';

class ProhoriApp extends StatefulWidget {
  const ProhoriApp({
    super.key,
    required this.engine,
    this.pickDirectory = pickDirectoryWithSystemDialog,
    this.initialThemeMode = ThemeMode.system,
  });

  final ProhoriEngine engine;
  final DirectoryPicker pickDirectory;

  /// Dark-first, per the design direction.
  final ThemeMode initialThemeMode;

  @override
  State<ProhoriApp> createState() => _ProhoriAppState();
}

class _ProhoriAppState extends State<ProhoriApp> {
  late final _themeMode = ValueNotifier(widget.initialThemeMode);

  @override
  void dispose() {
    _themeMode.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return ValueListenableBuilder(
      valueListenable: _themeMode,
      builder: (context, mode, _) => MaterialApp(
        title: 'Prohori',
        debugShowCheckedModeBanner: false,
        theme: lightTheme(),
        darkTheme: darkTheme(),
        themeMode: mode,
        home: AppShell(
          engine: widget.engine,
          themeMode: _themeMode,
          pickDirectory: widget.pickDirectory,
        ),
      ),
    );
  }
}

/// Shown if the engine cannot start (e.g. the database cannot be opened).
class StartupErrorApp extends StatelessWidget {
  const StartupErrorApp({super.key, required this.error});
  final String error;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Prohori',
    debugShowCheckedModeBanner: false,
    theme: darkTheme(),
    home: Scaffold(
      body: Center(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(CupertinoIcons.exclamationmark_circle, size: 40),
              const SizedBox(height: 12),
              const Text('Prohori could not start its engine.'),
              const SizedBox(height: 8),
              SelectableText(error),
            ],
          ),
        ),
      ),
    ),
  );
}
