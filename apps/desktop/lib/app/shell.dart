import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../data/engine.dart';
import 'theme.dart';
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

  static bool get _mac => defaultTargetPlatform == TargetPlatform.macOS;

  static const _digits = [
    LogicalKeyboardKey.digit1,
    LogicalKeyboardKey.digit2,
    LogicalKeyboardKey.digit3,
    LogicalKeyboardKey.digit4,
    LogicalKeyboardKey.digit5,
    LogicalKeyboardKey.digit6,
    LogicalKeyboardKey.digit7,
  ];

  /// ⌘1–⌘7 open the sidebar sections in order and ⌘, opens Settings (the
  /// macOS convention); Ctrl is used instead of ⌘ on other platforms.
  SingleActivator _key(LogicalKeyboardKey k) =>
      SingleActivator(k, meta: _mac, control: !_mac);

  Map<ShortcutActivator, VoidCallback> get _shortcuts => {
    for (var i = 0; i < _digits.length; i++)
      _key(_digits[i]): () => _go(Section.values[i]),
    _key(LogicalKeyboardKey.comma): () => _go(Section.settings),
  };

  /// The macOS menu bar: app menu with Settings…, a View menu listing the
  /// sections with their shortcuts, and the standard Window menu.
  List<PlatformMenuItem> get _menus => [
    PlatformMenu(
      label: 'Prohori',
      menus: [
        const PlatformProvidedMenuItem(
          type: PlatformProvidedMenuItemType.about,
        ),
        PlatformMenuItemGroup(
          members: [
            PlatformMenuItem(
              label: 'Settings…',
              shortcut: _key(LogicalKeyboardKey.comma),
              onSelected: () => _go(Section.settings),
            ),
          ],
        ),
        const PlatformMenuItemGroup(
          members: [
            PlatformProvidedMenuItem(
              type: PlatformProvidedMenuItemType.servicesSubmenu,
            ),
          ],
        ),
        const PlatformMenuItemGroup(
          members: [
            PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.hide),
            PlatformProvidedMenuItem(
              type: PlatformProvidedMenuItemType.hideOtherApplications,
            ),
            PlatformProvidedMenuItem(
              type: PlatformProvidedMenuItemType.showAllApplications,
            ),
          ],
        ),
        const PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.quit),
      ],
    ),
    PlatformMenu(
      label: 'View',
      menus: [
        PlatformMenuItemGroup(
          members: [
            for (var i = 0; i < _digits.length; i++)
              PlatformMenuItem(
                label: _titles[Section.values[i]]!,
                shortcut: _key(_digits[i]),
                onSelected: () => _go(Section.values[i]),
              ),
          ],
        ),
        const PlatformProvidedMenuItem(
          type: PlatformProvidedMenuItemType.toggleFullScreen,
        ),
      ],
    ),
    const PlatformMenu(
      label: 'Window',
      menus: [
        PlatformProvidedMenuItem(
          type: PlatformProvidedMenuItemType.minimizeWindow,
        ),
        PlatformProvidedMenuItem(type: PlatformProvidedMenuItemType.zoomWindow),
        PlatformProvidedMenuItem(
          type: PlatformProvidedMenuItemType.arrangeWindowsInFront,
        ),
      ],
    ),
  ];

  static const _titles = {
    Section.overview: 'Overview',
    Section.applications: 'Applications',
    Section.explorer: 'Explorer',
    Section.cleanup: 'Cleanup',
    Section.quarantine: 'Quarantine',
    Section.insights: 'Insights',
    Section.automation: 'Automation',
  };

  @override
  Widget build(BuildContext context) {
    Widget app = CallbackShortcuts(
      bindings: _shortcuts,
      child: Focus(autofocus: true, skipTraversal: true, child: _window()),
    );
    // Platform menus exist only on macOS; elsewhere shortcuts still work.
    if (_mac) app = PlatformMenuBar(menus: _menus, child: app);
    return app;
  }

  Widget _window() {
    return Scaffold(
      body: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _Sidebar(selected: _section, onSelect: _go),
          Expanded(child: FocusTraversalGroup(child: _page())),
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

/// One sidebar destination: HIG source-list rows use SF Symbols-style glyphs
/// tinted with the accent colour.
typedef _Item = ({Section section, String label, IconData icon});

const List<(String?, List<_Item>)> _groups = [
  (
    null,
    [
      (
        section: Section.overview,
        label: 'Overview',
        icon: CupertinoIcons.square_grid_2x2,
      ),
    ],
  ),
  (
    'Storage',
    [
      (
        section: Section.applications,
        label: 'Applications',
        icon: CupertinoIcons.square_stack_3d_up,
      ),
      (
        section: Section.explorer,
        label: 'Explorer',
        icon: CupertinoIcons.folder,
      ),
    ],
  ),
  (
    'Reclaim Space',
    [
      (
        section: Section.cleanup,
        label: 'Cleanup',
        icon: CupertinoIcons.sparkles,
      ),
      (
        section: Section.quarantine,
        label: 'Quarantine',
        icon: CupertinoIcons.archivebox,
      ),
    ],
  ),
  (
    'History',
    [
      (
        section: Section.insights,
        label: 'Insights',
        icon: CupertinoIcons.chart_bar,
      ),
      (
        section: Section.automation,
        label: 'Automation',
        icon: CupertinoIcons.clock,
      ),
    ],
  ),
];

const _Item _settings = (
  section: Section.settings,
  label: 'Settings',
  icon: CupertinoIcons.gear_alt,
);

/// macOS-style source list: app identity, grouped destinations with section
/// headings, and Settings pinned to the bottom.
class _Sidebar extends StatelessWidget {
  const _Sidebar({required this.selected, required this.onSelect});
  final Section selected;
  final ValueChanged<Section> onSelect;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final scheme = t.colorScheme;
    Widget row(_Item i) => _SidebarRow(
      item: i,
      selected: i.section == selected,
      onTap: () => onSelect(i.section),
    );
    return Container(
      width: 224,
      decoration: BoxDecoration(
        color: scheme.surfaceContainerLow,
        border: Border(
          right: BorderSide(color: scheme.outlineVariant, width: 0.5),
        ),
      ),
      child: FocusTraversalGroup(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(18, 20, 18, 14),
              child: Semantics(
                label: 'Prohori',
                excludeSemantics: true,
                child: Row(
                  children: [
                    Container(
                      width: 28,
                      height: 28,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(7),
                        gradient: const LinearGradient(
                          begin: Alignment.topLeft,
                          end: Alignment.bottomRight,
                          colors: [Color(0xFF3FB6A8), Color(0xFF0F766E)],
                        ),
                      ),
                      child: const Icon(
                        CupertinoIcons.checkmark_shield_fill,
                        size: 17,
                        color: Colors.white,
                      ),
                    ),
                    const SizedBox(width: 10),
                    Text('Prohori', style: t.textTheme.titleMedium),
                  ],
                ),
              ),
            ),
            Expanded(
              child: ListView(
                padding: const EdgeInsets.symmetric(horizontal: 10),
                children: [
                  for (final (heading, items) in _groups) ...[
                    if (heading != null)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(10, 14, 10, 4),
                        child: Semantics(
                          header: true,
                          child: Text(
                            heading,
                            style: t.textTheme.labelSmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                        ),
                      ),
                    for (final i in items) row(i),
                  ],
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(10, 0, 10, 14),
              child: row(_settings),
            ),
          ],
        ),
      ),
    );
  }
}

class _SidebarRow extends StatelessWidget {
  const _SidebarRow({
    required this.item,
    required this.selected,
    required this.onTap,
  });
  final _Item item;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final scheme = t.colorScheme;
    const shape = RoundedRectangleBorder(
      borderRadius: BorderRadius.all(Radius.circular(6)),
    );
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 1),
      child: Semantics(
        button: true,
        selected: selected,
        child: Material(
          // System Settings style: the selected row is filled with the accent.
          color: selected
              ? (t.brightness == Brightness.dark
                    ? ProhoriColors.sidebarSelectionDark
                    : ProhoriColors.sidebarSelectionLight)
              : Colors.transparent,
          shape: shape,
          child: InkWell(
            customBorder: shape,
            onTap: onTap,
            child: SizedBox(
              height: 30,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 10),
                child: Row(
                  children: [
                    Icon(
                      item.icon,
                      size: 16,
                      color: selected ? Colors.white : scheme.primary,
                    ),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        item.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: t.textTheme.bodyMedium?.copyWith(
                          color: selected ? Colors.white : scheme.onSurface,
                          fontWeight: selected
                              ? FontWeight.w600
                              : FontWeight.w400,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
