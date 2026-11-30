import 'package:material_ui/material_ui.dart';

import '../data/engine.dart';
import '../features/applications/applications_page.dart';
import '../features/automation/automation_controller.dart';
import '../features/automation/automation_page.dart';
import '../features/applications/discovery_controller.dart';
import '../features/cleanup/cleanup_center_page.dart';
import '../features/cleanup/cleanup_controller.dart';
import '../features/explorer/scan_controller.dart';
import '../features/explorer/storage_explorer_page.dart';
import '../features/insights/insights_controller.dart';
import '../features/insights/insights_page.dart';
import '../features/overview/overview_page.dart';
import '../features/quarantine/quarantine_controller.dart';
import '../features/quarantine/quarantine_page.dart';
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
  late final ScanController _scan;
  late final DiscoveryController _discovery;
  late final QuarantineController _quarantine;
  late final CleanupController _cleanup;
  late final InsightsController _insights;
  late final AutomationController _automation;
  Section _section = Section.overview;

  @override
  void initState() {
    super.initState();
    // Created eagerly so dispose() never constructs (and starts work in) a controller.
    _scan = ScanController(widget.engine)..refreshHistory();
    _discovery = DiscoveryController(widget.engine)..loadLatest();
    _quarantine = QuarantineController(widget.engine)..refresh();
    _insights = InsightsController(widget.engine)..refresh();
    _automation = AutomationController(widget.engine)..refresh();
    _discovery.onCompleted = _insights.refresh;
    _scan.onFinished = _insights.refresh;
    _cleanup = CleanupController(widget.engine)
      ..onOperationFinished = () {
        _quarantine.refresh();
        _discovery.loadLatest();
        _insights.refresh();
      };
  }

  @override
  void dispose() {
    _scan.dispose();
    _discovery.dispose();
    _quarantine.dispose();
    _cleanup.dispose();
    _insights.dispose();
    _automation.dispose();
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
      insights: _insights,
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
    Section.cleanup => CleanupCenterPage(controller: _cleanup),
    Section.quarantine => QuarantinePage(
      controller: _quarantine,
      quarantinePath: widget.engine.info.quarantinePath,
    ),
    Section.insights => InsightsPage(controller: _insights),
    Section.automation => AutomationPage(
      controller: _automation,
      pickDirectory: widget.pickDirectory,
    ),
  };
}
