import 'package:material_ui/material_ui.dart';

import '../../core/widgets/common.dart';
import '../../data/engine.dart';

class SettingsPage extends StatelessWidget {
  const SettingsPage({super.key, required this.info, required this.themeMode});

  final EngineInfo info;
  final ValueNotifier<ThemeMode> themeMode;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return ListView(
      padding: const EdgeInsets.all(20),
      children: [
        const SectionHeader('Settings'),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Row(
              children: [
                const Expanded(child: Text('Theme')),
                ValueListenableBuilder(
                  valueListenable: themeMode,
                  builder: (context, mode, _) => SegmentedButton<ThemeMode>(
                    segments: const [
                      ButtonSegment(value: ThemeMode.dark, label: Text('Dark')),
                      ButtonSegment(
                        value: ThemeMode.light,
                        label: Text('Light'),
                      ),
                      ButtonSegment(
                        value: ThemeMode.system,
                        label: Text('System'),
                      ),
                    ],
                    selected: {mode},
                    onSelectionChanged: (s) => themeMode.value = s.first,
                  ),
                ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 20),
        const SectionHeader('Privacy'),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Text(
              'Prohori works entirely offline. It has no account, telemetry, analytics or '
              'network requests. Scan history (paths and sizes, never file contents) is stored '
              'only in the local database below.',
              style: t.textTheme.bodyMedium,
            ),
          ),
        ),
        const SizedBox(height: 20),
        const SectionHeader('Diagnostics'),
        Card(
          child: Column(
            children: [
              _row('Engine version', info.engineVersion),
              _row('Database schema', 'v${info.schemaVersion}'),
              _row('Data location', info.databasePath),
              _row(
                'Allocated size reporting',
                info.allocatedSizeSupported
                    ? 'Supported'
                    : 'Not supported on this platform',
              ),
              _row(
                'Interrupted scans recovered at start',
                '${info.interruptedScansRecovered}',
              ),
              _row(
                'Interrupted detections recovered at start',
                '${info.interruptedDiscoveriesRecovered}',
              ),
              _row(
                'Quarantine location',
                info.quarantinePath ?? 'Unavailable on this platform',
              ),
              _row(
                'Cleanup items reconciled at start',
                '${info.cleanupItemsReconciled}',
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _row(String k, String v) =>
      ListTile(dense: true, title: Text(k), subtitle: SelectableText(v));
}
