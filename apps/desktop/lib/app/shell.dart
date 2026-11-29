import 'package:material_ui/material_ui.dart';

import '../data/engine.dart';
import '../features/applications/applications_page.dart';
import '../features/applications/discovery_controller.dart';
import '../features/explorer/scan_controller.dart';
import '../features/explorer/storage_explorer_page.dart';
import '../features/overview/overview_page.dart';
import '../features/planned/planned_page.dart';
import '../features/settings/settings_page.dart';

enum Section {
  overview,
  applications,
  explorer,
  cleanup,
  quarantine,
  insights,
  automation,
  settings,
}

class AppShell extends StatefulWidget {
  const AppShell({
    super.key,
    required this.engine,
    required this.themeMode,
    this.pickDirectory = pickDirectoryWithSystemDialog,
  });

  final ProhoriEngine engine;
  final ValueNotifier<ThemeMode> themeMode;
  final DirectoryPicker pickDirectory;

  @override
  State<AppShell> createState() => _AppShellState();
}

class _AppShellState extends State<AppShell> {
  late final ScanController _scan = ScanController(widget.engine)
    ..refreshHistory();
  late final DiscoveryController _discovery = DiscoveryController(widget.engine)
    ..loadLatest();
  Section _section = Section.overview;

  @override
  void dispose() {
    _scan.dispose();
    _discovery.dispose();
    super.dispose();
  }

  void _go(Section s) => setState(() => _section = s);

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Scaffold(
      body: Row(
        children: [
          NavigationRail(
            selectedIndex: _section.index,
            onDestinationSelected: (i) => _go(Section.values[i]),
            leading: Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: Semantics(
                label: 'Prohori',
                child: Icon(
                  Icons.shield_outlined,
                  color: scheme.primary,
                  size: 28,
                ),
              ),
            ),
            destinations: const [
              NavigationRailDestination(
                icon: Icon(Icons.dashboard_outlined),
                label: Text('Overview'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.apps_outlined),
                label: Text('Applications'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.account_tree_outlined),
                label: Text('Explorer'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.cleaning_services_outlined),
                label: Text('Cleanup'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.inventory_2_outlined),
                label: Text('Quarantine'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.insights_outlined),
                label: Text('Insights'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.schedule_outlined),
                label: Text('Automation'),
              ),
              NavigationRailDestination(
                icon: Icon(Icons.settings_outlined),
                label: Text('Settings'),
              ),
            ],
          ),
          const VerticalDivider(width: 1),
          Expanded(child: _page()),
        ],
      ),
    );
  }

  Widget _page() => switch (_section) {
    Section.overview => OverviewPage(
      controller: _scan,
      discovery: _discovery,
      onOpenApplications: () => _go(Section.applications),
      onNewScan: () => _go(Section.explorer),
      onOpenScan: (id) async {
        await _scan.openFromHistory(id);
        _go(Section.explorer);
      },
    ),
    Section.explorer => StorageExplorerPage(
      controller: _scan,
      engineInfo: widget.engine.info,
      pickDirectory: widget.pickDirectory,
    ),
    Section.settings => SettingsPage(
      info: widget.engine.info,
      themeMode: widget.themeMode,
    ),
    Section.applications => ApplicationsPage(controller: _discovery),
    Section.cleanup => const PlannedPage(
      title: 'Cleanup Center',
      phase: 'Phase 3',
      icon: Icons.cleaning_services_outlined,
      description:
          'Reviewed, explicitly approved cleanup of verified-disposable data, with '
          'revalidation before every change. This build cannot modify or delete any file.',
    ),
    Section.quarantine => const PlannedPage(
      title: 'Quarantine',
      phase: 'Phase 3',
      icon: Icons.inventory_2_outlined,
      description: 'Recoverable holding area for cleaned items, with restore and conflict handling.',
    ),
    Section.insights => const PlannedPage(
      title: 'Insights',
      phase: 'Phase 5',
      icon: Icons.insights_outlined,
      description: 'Storage trends across scan history.',
    ),
    Section.automation => const PlannedPage(
      title: 'Automation',
      phase: 'Phase 5',
      icon: Icons.schedule_outlined,
      description: 'Scheduled read-only scans. Scheduled cleanup will always require approval.',
    ),
  };
}
