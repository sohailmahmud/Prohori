import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../app/theme.dart';
import '../../core/format.dart';
import '../../core/paths.dart';
import '../../core/status.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import 'cleanup_controller.dart';

class CleanupCenterPage extends StatelessWidget {
  const CleanupCenterPage({super.key, required this.controller});
  final CleanupController controller;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) {
        final c = controller;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(
              child: ListView(
                padding: const EdgeInsets.fromLTRB(28, 26, 28, 28),
                children: [
                  PageHeader(
                    'Cleanup Center',
                    subtitle:
                        'Nothing is deleted here. Approved items are moved to Prohori\'s quarantine, '
                        'after every item is checked again, and can be restored.',
                    trailing: FilledButton.icon(
                      key: const Key('review-cleanup'),
                      onPressed:
                          c.phase == CleanupPhase.previewing ||
                              c.phase == CleanupPhase.executing
                          ? null
                          : c.review,
                      icon: const Icon(
                        CupertinoIcons.checkmark_rectangle,
                        size: 18,
                      ),
                      label: Text(
                        c.preview == null ? 'Review cleanup' : 'Review again',
                      ),
                    ),
                  ),
                  ..._body(context, c),
                ],
              ),
            ),
            if (c.phase == CleanupPhase.reviewing &&
                (c.preview?.candidates.isNotEmpty ?? false))
              _ApprovalBar(controller: c),
          ],
        );
      },
    );
  }

  List<Widget> _body(BuildContext context, CleanupController c) {
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    switch (c.phase) {
      case CleanupPhase.idle:
        return const [
          EmptyState(
            icon: CupertinoIcons.checkmark_rectangle,
            title: 'Review before anything changes',
            body:
                'Prohori detects your tools again, checks each item\'s classification, size, identity '
                'and whether its tool is running, then shows exactly what could be moved and why. '
                'Protected and unknown data is never offered.',
          ),
        ];
      case CleanupPhase.previewing:
        return const [
          Padding(
            padding: EdgeInsets.all(32),
            child: Center(child: CircularProgressIndicator()),
          ),
        ];
      case CleanupPhase.failed:
        return [
          EmptyState(
            icon: CupertinoIcons.exclamationmark_circle,
            title: 'Cleanup could not continue',
            body: c.error,
          ),
        ];
      case CleanupPhase.reviewing:
      case CleanupPhase.executing:
      case CleanupPhase.finished:
        break;
    }
    final p = c.preview!;
    final groups = <String, List<CleanupCandidateDto>>{};
    for (final cand in p.candidates) {
      groups.putIfAbsent(cand.appName, () => []).add(cand);
    }
    return [
      if (c.phase == CleanupPhase.finished && c.summary != null)
        _summary(context, c.summary!),
      if (c.phase == CleanupPhase.executing)
        const Padding(
          padding: EdgeInsets.only(bottom: 12),
          child: LinearProgressIndicator(),
        ),
      if (c.isExpired && c.phase == CleanupPhase.reviewing)
        Padding(
          padding: const EdgeInsets.only(bottom: 8),
          child: Text(
            'This review has expired. Review again before approving anything.',
            style: TextStyle(color: t.colorScheme.error),
          ),
        ),
      Text(
        'Not offered: ${countOf(p.notOfferedProtected, 'protected item')}, '
        '${countOf(p.notOfferedUnknown, 'unknown item')}, '
        '${countOf(p.notOfferedHighRiskReview, 'higher-risk review item')}.',
        style: muted,
      ),
      if (!p.quarantineAvailable)
        Text(
          'Quarantine is unavailable, so nothing can be cleaned.',
          style: TextStyle(color: t.colorScheme.error),
        ),
      const SizedBox(height: 12),
      if (p.candidates.isEmpty)
        const EmptyState(
          icon: CupertinoIcons.checkmark_seal,
          title: 'Nothing to clean',
          body: 'No detected data is both safe enough to offer and currently present.',
        ),
      for (final e in groups.entries) ...[
        Text(e.key, style: t.textTheme.titleMedium),
        const SizedBox(height: 6),
        Card(
          child: Column(
            children: separated([
              for (final cand in e.value)
                _CandidateTile(controller: c, candidate: cand),
            ], indent: 56),
          ),
        ),
        const SizedBox(height: 16),
      ],
    ];
  }

  Widget _summary(BuildContext context, CleanupEvent s) {
    final t = Theme.of(context);
    final ok = s.operationState == CleanupOperationStateDto.completed;
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(14),
        child: Row(
          children: [
            Icon(
              ok ? CupertinoIcons.checkmark_circle : CupertinoIcons.info_circle,
              color: ok ? t.colorScheme.primary : t.colorScheme.tertiary,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                '${countOf(s.quarantinedCount, 'item')} (${formatBytes(s.quarantinedBytes)}) moved to quarantine'
                '${s.notMovedCount > 0 ? ', ${countOf(s.notMovedCount, 'item')} not moved (see below)' : ''}. '
                'Restore them from Quarantine at any time.',
                key: const Key('cleanup-summary'),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _CandidateTile extends StatelessWidget {
  const _CandidateTile({required this.controller, required this.candidate});
  final CleanupController controller;
  final CleanupCandidateDto candidate;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final x = candidate;
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final result = c.results[x.id];
    final reviewing = c.phase == CleanupPhase.reviewing;
    final blocked = x.blockers.isNotEmpty;
    return ExpansionTile(
      key: Key('candidate-${x.id}'),
      initiallyExpanded: blocked || x.requiresAcknowledgement,
      leading: Checkbox(
        key: Key('select-${x.id}'),
        semanticLabel:
            'Select ${x.path.split(RegExp(r'[/\\]')).last} for cleanup',
        value: c.selected.contains(x.id),
        onChanged: reviewing && c.canSelect(x)
            ? (v) => c.setSelected(x.id, v ?? false)
            : null,
      ),
      title: Row(
        children: [
          Expanded(
            child: Text(
              x.path.split(RegExp(r'[/\\]')).last,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
            ),
          ),
          classificationChip(context, x.classification),
          const SizedBox(width: 12),
          SizedBox(
            width: 90,
            child: Text(
              x.logicalBytes == null ? '—' : formatBytes(x.logicalBytes!),
              textAlign: TextAlign.end,
              style: const TextStyle(
                fontFeatures: [FontFeature.tabularFigures()],
              ),
            ),
          ),
        ],
      ),
      subtitle: result != null
          ? Text(
              _resultLabel(result),
              style: TextStyle(color: _resultColor(context, result.state)),
            )
          : blocked
          ? Text(
              x.blockers.first,
              maxLines: 2,
              style: TextStyle(color: t.colorScheme.error),
            )
          : Text(
              x.evidenceSummary,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: muted,
            ),
      childrenPadding: const EdgeInsets.fromLTRB(72, 0, 16, 12),
      expandedCrossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SelectableText(tildePath(x.path), style: t.textTheme.bodySmall),
        const SizedBox(height: 6),
        _kv(context, 'Why', x.evidenceSummary),
        _kv(context, 'Method', x.method),
        _kv(context, 'Recovery', x.recovery),
        _kv(
          context,
          'Size',
          x.fileCount == null
              ? 'not measured'
              : '${formatBytes(x.logicalBytes!)} in ${countOf(x.fileCount!, 'file')}',
        ),
        for (final q in x.consequences) _bullet(context, q),
        if (x.sourceUrl != null)
          SelectableText('Source: ${x.sourceUrl}', style: muted),
        for (final n in x.policyNotes) _bullet(context, n),
        for (final b in x.blockers)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Row(
              children: [
                Icon(
                  CupertinoIcons.nosign,
                  size: 14,
                  color: t.colorScheme.error,
                ),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(b, style: TextStyle(color: t.colorScheme.error)),
                ),
              ],
            ),
          ),
        if (x.requiresAcknowledgement && !blocked)
          CheckboxListTile(
            key: Key('ack-${x.id}'),
            contentPadding: EdgeInsets.zero,
            controlAffinity: ListTileControlAffinity.leading,
            dense: true,
            value: c.acknowledged.contains(x.id),
            onChanged: reviewing
                ? (v) => c.setAcknowledged(x.id, v ?? false)
                : null,
            title: const Text(
              'I have reviewed this item and accept the consequences above.',
            ),
          ),
      ],
    );
  }

  Widget _kv(BuildContext context, String k, String v) => Padding(
    padding: const EdgeInsets.only(top: 2),
    child: Text.rich(
      TextSpan(
        children: [
          TextSpan(
            text: '$k: ',
            style: const TextStyle(fontWeight: FontWeight.w600),
          ),
          TextSpan(text: v),
        ],
      ),
    ),
  );

  Widget _bullet(BuildContext context, String s) =>
      Padding(padding: const EdgeInsets.only(top: 2), child: Text('• $s'));

  String _resultLabel(ItemResult r) => switch (r.state) {
    CleanupItemStateDto.quarantined => 'Moved to quarantine.',
    _ => r.detail,
  };

  Color _resultColor(BuildContext context, CleanupItemStateDto s) =>
      switch (s) {
        CleanupItemStateDto.quarantined => Theme.of(
          context,
        ).colorScheme.primary,
        CleanupItemStateDto.recoveryRequired ||
        CleanupItemStateDto.failed => Theme.of(context).colorScheme.error,
        _ => Theme.of(context).colorScheme.tertiary,
      };
}

class _ApprovalBar extends StatelessWidget {
  const _ApprovalBar({required this.controller});
  final CleanupController controller;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final t = Theme.of(context);
    // A macOS bottom bar: the window chrome tone with a hairline above it.
    return DecoratedBox(
      decoration: BoxDecoration(
        color: t.colorScheme.surfaceContainerLow,
        border: Border(
          top: BorderSide(color: t.colorScheme.outlineVariant, width: 0.5),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 12),
        child: Row(
          children: [
            Expanded(
              child: Text(
                '${countOf(c.selected.length, 'item')} selected · ${formatBytes(c.selectedBytes)}',
                key: const Key('selection-summary'),
              ),
            ),
            FilledButton.icon(
              key: const Key('approve-cleanup'),
              style: destructiveButtonStyle(),
              onPressed: c.canApprove ? () => _confirm(context, c) : null,
              icon: const Icon(CupertinoIcons.tray_arrow_down, size: 18),
              label: const Text('Move to quarantine…'),
            ),
          ],
        ),
      ),
    );
  }

  Future<void> _confirm(BuildContext context, CleanupController c) async {
    final items = c.selectedCandidates.toList();
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => _ConfirmDialog(items: items, bytes: c.selectedBytes),
    );
    if (ok == true) await c.execute(understandsQuarantineIsNotBackup: true);
  }
}

class _ConfirmDialog extends StatefulWidget {
  const _ConfirmDialog({required this.items, required this.bytes});
  final List<CleanupCandidateDto> items;
  final int bytes;

  @override
  State<_ConfirmDialog> createState() => _ConfirmDialogState();
}

class _ConfirmDialogState extends State<_ConfirmDialog> {
  bool _understood = false;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return AlertDialog(
      title: Text(
        'Move ${countOf(widget.items.length, 'item')} to quarantine?',
      ),
      content: SizedBox(
        width: 560,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '${formatBytes(widget.bytes)} will be moved out of these locations:',
            ),
            const SizedBox(height: 8),
            ConstrainedBox(
              constraints: const BoxConstraints(maxHeight: 200),
              child: ListView(
                shrinkWrap: true,
                children: [
                  for (final i in widget.items)
                    Text(
                      '• ${tildePath(i.path)} (${i.appName}, ${classificationLabel(i.classification)})',
                      style: t.textTheme.bodySmall,
                    ),
                ],
              ),
            ),
            const SizedBox(height: 12),
            const Text(
              'Each item is checked again immediately before it moves. Anything that changed since this '
              'review, or whose tool is running, is skipped.',
            ),
            CheckboxListTile(
              key: const Key('understand-not-backup'),
              contentPadding: EdgeInsets.zero,
              controlAffinity: ListTileControlAffinity.leading,
              value: _understood,
              onChanged: (v) => setState(() => _understood = v ?? false),
              title: const Text(
                'I understand quarantine is not a backup. Deleting items from quarantine later is permanent.',
              ),
            ),
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context, false),
          child: const Text('Cancel'),
        ),
        FilledButton(
          key: const Key('confirm-move'),
          style: destructiveButtonStyle(),
          onPressed: _understood ? () => Navigator.pop(context, true) : null,
          child: Text('Move ${countOf(widget.items.length, 'item')}'),
        ),
      ],
    );
  }
}
