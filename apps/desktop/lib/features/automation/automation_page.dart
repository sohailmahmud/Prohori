import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/paths.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import '../explorer/storage_explorer_page.dart' show DirectoryPicker;
import 'automation_controller.dart';

class AutomationPage extends StatelessWidget {
  const AutomationPage({
    super.key,
    required this.controller,
    required this.pickDirectory,
  });
  final AutomationController controller;
  final DirectoryPicker pickDirectory;

  static const _labels = {
    0: 'Off',
    6: 'Every 6 hours',
    24: 'Daily',
    168: 'Weekly',
  };

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final c = controller;
        final t = Theme.of(context);
        final muted = t.textTheme.bodySmall?.copyWith(
          color: t.colorScheme.onSurfaceVariant,
        );
        if (!c.loaded) {
          return const Center(child: CircularProgressIndicator());
        }
        final s = c.schedule;
        return ToolbarPage(
          header: const PageHeader(
            'Automation',
            subtitle:
                'Scheduled scans are read-only. Nothing is ever cleaned automatically: '
                'cleanup always needs your review and approval.',
          ),
          child: ListView(
            padding: ToolbarPage.padding,
            children: [
              if (c.error != null)
                Padding(
                  padding: const EdgeInsets.only(bottom: 12),
                  child: Row(
                    children: [
                      Icon(
                        CupertinoIcons.nosign,
                        size: 18,
                        color: t.colorScheme.error,
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          c.error!,
                          key: const Key('automation-error'),
                          style: TextStyle(color: t.colorScheme.error),
                        ),
                      ),
                    ],
                  ),
                ),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text('Scheduled scans', style: t.textTheme.titleMedium),
                      const SizedBox(height: 4),
                      Text(
                        'Detects your tools and re-scans the folders below while Prohori is open. '
                        'Prohori has no background service and sends no system notifications; results appear here, '
                        'in Applications and in Insights.',
                        style: muted,
                      ),
                      const SizedBox(height: 12),
                      if (s != null)
                        SegmentedButton<int>(
                          showSelectedIcon: false,
                          key: const Key('schedule-interval'),
                          segments: [
                            for (final h in s.allowedIntervalsHours)
                              ButtonSegment(
                                value: h,
                                label: Text(_labels[h] ?? '$h h'),
                              ),
                          ],
                          selected: {s.detectionIntervalHours},
                          onSelectionChanged: (v) => c.setInterval(v.first),
                        ),
                      const SizedBox(height: 8),
                      if (s != null)
                        Text(
                          _status(s),
                          key: const Key('schedule-status'),
                          style: muted,
                        ),
                      const SizedBox(height: 12),
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              'Folders to re-scan',
                              style: t.textTheme.labelLarge,
                            ),
                          ),
                          TextButton.icon(
                            key: const Key('add-scan-root'),
                            onPressed: () async {
                              final p = await pickDirectory();
                              if (p != null) await c.addScanRoot(p);
                            },
                            icon: const Icon(CupertinoIcons.plus, size: 18),
                            label: const Text('Add folder…'),
                          ),
                        ],
                      ),
                      if (s == null || s.scanRoots.isEmpty)
                        Text(
                          'None. Only tool detection runs on schedule.',
                          style: muted,
                        )
                      else
                        for (final r in s.scanRoots)
                          ListTile(
                            dense: true,
                            contentPadding: EdgeInsets.zero,
                            leading: const Icon(
                              CupertinoIcons.folder,
                              size: 18,
                            ),
                            title: Text(tildePath(r)),
                            trailing: IconButton(
                              tooltip: 'Stop re-scanning this folder',
                              icon: const Icon(CupertinoIcons.xmark, size: 18),
                              onPressed: () => c.removeScanRoot(r),
                            ),
                          ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 16),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              'Your rules',
                              style: t.textTheme.titleMedium,
                            ),
                          ),
                          TextButton.icon(
                            key: const Key('add-protect-rule'),
                            onPressed: () =>
                                _add(context, UserRuleKindDto.protect),
                            icon: const Icon(CupertinoIcons.shield, size: 18),
                            label: const Text('Protect a folder…'),
                          ),
                          const SizedBox(width: 8),
                          TextButton.icon(
                            key: const Key('add-review-rule'),
                            onPressed: () =>
                                _add(context, UserRuleKindDto.review),
                            icon: const Icon(
                              CupertinoIcons.list_bullet,
                              size: 18,
                            ),
                            label: const Text('Add folder for review…'),
                          ),
                        ],
                      ),
                      Text(
                        'Protect rules keep a folder, everything in it, and anything containing it out of cleanup. '
                        'Review rules can only offer a folder as a low-risk item you must acknowledge; they never mark '
                        'anything disposable and are refused if the folder overlaps data a tool\'s rules already classify.',
                        style: muted,
                      ),
                      const SizedBox(height: 8),
                      if (c.rules.isEmpty)
                        Text('No rules yet.', style: muted)
                      else
                        for (final r in c.rules)
                          ListTile(
                            key: Key('rule-${r.id}'),
                            dense: true,
                            contentPadding: EdgeInsets.zero,
                            leading: Icon(
                              r.kind == UserRuleKindDto.protect
                                  ? CupertinoIcons.shield
                                  : CupertinoIcons.list_bullet,
                              size: 18,
                            ),
                            title: Text(tildePath(r.path)),
                            subtitle: Text(
                              [
                                r.kind == UserRuleKindDto.protect
                                    ? 'Protect'
                                    : 'Review',
                                if (r.note.isNotEmpty) r.note,
                                'added ${formatTimestamp(r.createdAtMs)}',
                              ].join(' · '),
                            ),
                            trailing: IconButton(
                              tooltip: 'Delete rule',
                              icon: const Icon(CupertinoIcons.trash, size: 18),
                              onPressed: () => c.deleteRule(r.id),
                            ),
                          ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  String _status(ScheduleDto s) {
    if (s.detectionIntervalHours == 0) return 'Off.';
    final last = s.lastRunMs == null ? 'never' : formatTimestamp(s.lastRunMs!);
    final next = s.nextRunMs == null
        ? 'within a minute'
        : formatTimestamp(s.nextRunMs!);
    return 'Last run: $last · Next: $next (while Prohori is open).';
  }

  Future<void> _add(BuildContext context, UserRuleKindDto kind) async {
    final path = await pickDirectory();
    if (path == null || !context.mounted) return;
    final note = await showSheet<String>(
      context: context,
      builder: (_) => _RuleDialog(kind: kind, path: path),
    );
    if (note != null) await controller.addRule(path, kind, note);
  }
}

class _RuleDialog extends StatefulWidget {
  const _RuleDialog({required this.kind, required this.path});
  final UserRuleKindDto kind;
  final String path;

  @override
  State<_RuleDialog> createState() => _RuleDialogState();
}

class _RuleDialogState extends State<_RuleDialog> {
  final _note = TextEditingController();

  @override
  void dispose() {
    _note.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final protect = widget.kind == UserRuleKindDto.protect;
    return AlertDialog(
      title: Text(
        protect ? 'Protect this folder?' : 'Add this folder for review?',
      ),
      content: SizedBox(
        width: 520,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SelectableText(tildePath(widget.path)),
            const SizedBox(height: 8),
            Text(
              protect
                  ? 'Nothing at, inside, or containing this folder will ever be offered for cleanup.'
                  : 'It will appear in the Cleanup Center as "Needs review", unselected. Prohori has no evidence '
                        'about what it holds; you must review and acknowledge it before it can be moved to quarantine.',
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('rule-note'),
              controller: _note,
              maxLength: 200,
              decoration: const InputDecoration(labelText: 'Note (optional)'),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('confirm-rule'),
          onPressed: () => Navigator.pop(context, _note.text),
          child: Text(protect ? 'Protect' : 'Add for review'),
        ),
      ],
    );
  }
}
