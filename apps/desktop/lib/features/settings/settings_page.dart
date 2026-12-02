import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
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
    return ToolbarPage(
      header: const PageHeader('Settings'),
      child: ListView(
        padding: ToolbarPage.padding,
        children: [
          Card(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
              child: Row(
                children: [
                  const Expanded(child: Text('Theme')),
                  ValueListenableBuilder(
                    valueListenable: themeMode,
                    builder: (context, mode, _) => SegmentedButton<ThemeMode>(
                      showSelectedIcon: false,
                      segments: const [
                        ButtonSegment(
                          value: ThemeMode.dark,
                          label: Text('Dark'),
                        ),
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
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
              child: Text(
                'Prohori works entirely offline. It has no account, telemetry, analytics or '
                'network requests. Scan history (paths and sizes, never file contents) is stored '
                'only in the local database below.',
                style: t.textTheme.bodyMedium,
              ),
            ),
          ),
          const SizedBox(height: 20),
          const SectionHeader('About'),
          Card(
            child: Column(
              children: separated([
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 14,
                    vertical: 12,
                  ),
                  child: Text(
                    'Prohori is open source under the Apache License 2.0. '
                    'Copyright 2026 The Prohori Authors.',
                    style: t.textTheme.bodyMedium,
                  ),
                ),
                ListTile(
                  key: const Key('open-source-licenses'),
                  title: const Text('Open-source licenses'),
                  subtitle: const Text(
                    'Licenses of the Rust crates, Dart packages and font included in Prohori',
                  ),
                  trailing: const Icon(CupertinoIcons.chevron_right, size: 15),
                  onTap: () => showLicensePage(
                    context: context,
                    applicationName: 'Prohori',
                    applicationVersion: info.engineVersion,
                    applicationLegalese:
                        'Copyright 2026 The Prohori Authors.\n'
                        'Licensed under the Apache License, Version 2.0.',
                  ),
                ),
              ]),
            ),
          ),
          const SizedBox(height: 20),
          const SectionHeader('Diagnostics'),
          Card(
            child: Column(
              children: _separated(context, [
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
              ]),
            ),
          ),
        ],
      ),
    );
  }

  /// A macOS Settings-style form row: label on the left, value on the right.
  Widget _row(String k, String v) => Builder(
    builder: (context) {
      final t = Theme.of(context);
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Expanded(flex: 2, child: Text(k, style: t.textTheme.bodyMedium)),
            const SizedBox(width: 16),
            Expanded(
              flex: 3,
              child: SelectableText(
                v,
                textAlign: TextAlign.end,
                style: t.textTheme.bodyMedium?.copyWith(
                  color: t.colorScheme.onSurfaceVariant,
                ),
              ),
            ),
          ],
        ),
      );
    },
  );

  List<Widget> _separated(BuildContext context, List<Widget> rows) => [
    for (var i = 0; i < rows.length; i++) ...[
      if (i > 0) const Divider(indent: 14, endIndent: 0),
      rows[i],
    ],
  ];
}
