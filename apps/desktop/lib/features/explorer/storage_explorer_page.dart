import 'package:file_selector/file_selector.dart';
import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoIcons;
import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/widgets/common.dart';
import '../../data/engine.dart';
import 'report_view.dart';
import 'scan_controller.dart';

typedef DirectoryPicker = Future<String?> Function();

Future<String?> pickDirectoryWithSystemDialog() =>
    getDirectoryPath(confirmButtonText: 'Select folder to scan');

/// Scan setup, live progress and the resulting report.
class StorageExplorerPage extends StatelessWidget {
  const StorageExplorerPage({
    super.key,
    required this.controller,
    required this.engineInfo,
    this.pickDirectory = pickDirectoryWithSystemDialog,
  });

  final ScanController controller;
  final EngineInfo engineInfo;
  final DirectoryPicker pickDirectory;

  @override
  Widget build(BuildContext context) {
    return ListenableBuilder(
      listenable: controller,
      builder: (context, _) => ToolbarPage(
        header: const PageHeader(
          'Storage Explorer',
          subtitle: 'Read-only scan. Prohori measures sizes and never modifies, moves or deletes files.',
        ),
        child: Padding(
          padding: ToolbarPage.padding,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _ScanSetup(controller: controller, pickDirectory: pickDirectory),
              const SizedBox(height: 16),
              Expanded(child: _body(context)),
            ],
          ),
        ),
      ),
    );
  }

  Widget _body(BuildContext context) {
    final c = controller;
    switch (c.phase) {
      case ScanPhase.starting:
      case ScanPhase.running:
      case ScanPhase.cancelling:
        return _ProgressPanel(controller: c);
      case ScanPhase.failed:
        return EmptyState(
          icon: CupertinoIcons.exclamationmark_circle,
          title: 'Scan could not complete',
          body: c.error,
        );
      case ScanPhase.finished:
      case ScanPhase.idle:
        final r = c.report;
        if (r == null) {
          return const EmptyState(
            icon: CupertinoIcons.doc_text_search,
            title: 'Choose a folder to analyse',
            body:
                'Pick a project, cache or tool directory. Symlinks, junctions and other '
                'filesystems are not followed.',
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (c.warning != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Text(
                  c.warning!,
                  style: TextStyle(color: Theme.of(context).colorScheme.error),
                ),
              ),
            Expanded(
              child: ReportView(
                report: r,
                allocatedSupported: engineInfo.allocatedSizeSupported,
              ),
            ),
          ],
        );
    }
  }
}

class _ScanSetup extends StatelessWidget {
  const _ScanSetup({required this.controller, required this.pickDirectory});
  final ScanController controller;
  final DirectoryPicker pickDirectory;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final t = Theme.of(context);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(12),
        child: Row(
          children: [
            Icon(
              CupertinoIcons.folder_open,
              color: t.colorScheme.onSurfaceVariant,
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                c.selectedPath ?? 'No folder selected',
                key: const Key('selected-path'),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: c.selectedPath == null
                    ? t.textTheme.bodyMedium?.copyWith(
                        color: t.colorScheme.onSurfaceVariant,
                      )
                    : t.textTheme.bodyMedium,
              ),
            ),
            const SizedBox(width: 12),
            Tooltip(
              message: 'Do not enter mounted volumes or network shares below the selected folder',
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Checkbox(
                    value: c.stayOnFilesystem,
                    onChanged: c.isBusy
                        ? null
                        : (v) => c.setStayOnFilesystem(v ?? true),
                  ),
                  const Text('Stay on this filesystem'),
                ],
              ),
            ),
            const SizedBox(width: 12),
            OutlinedButton.icon(
              key: const Key('choose-folder'),
              onPressed: c.isBusy
                  ? null
                  : () async {
                      final p = await pickDirectory();
                      if (p != null) c.selectPath(p);
                    },
              icon: const Icon(CupertinoIcons.folder, size: 18),
              label: const Text('Choose folder…'),
            ),
            const SizedBox(width: 8),
            FilledButton.icon(
              key: const Key('start-scan'),
              onPressed: c.selectedPath == null || c.isBusy ? null : c.start,
              icon: const Icon(CupertinoIcons.play_fill, size: 18),
              label: const Text('Start scan'),
            ),
          ],
        ),
      ),
    );
  }
}

class _ProgressPanel extends StatelessWidget {
  const _ProgressPanel({required this.controller});
  final ScanController controller;

  @override
  Widget build(BuildContext context) {
    final c = controller;
    final p = c.progress;
    final t = Theme.of(context);
    final cancelling = c.phase == ScanPhase.cancelling;
    return Align(
      alignment: Alignment.topCenter,
      child: Card(
        child: Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Text(
                      cancelling ? 'Cancelling…' : 'Scanning…',
                      style: t.textTheme.titleMedium,
                    ),
                  ),
                  OutlinedButton(
                    key: const Key('cancel-scan'),
                    onPressed: cancelling ? null : c.cancel,
                    child: const Text('Cancel'),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Semantics(
                label: 'Scan in progress',
                child: const LinearProgressIndicator(),
              ),
              const SizedBox(height: 12),
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  _box(
                    'Measured',
                    p == null ? null : formatBytes(p.logicalBytes),
                  ),
                  _box('Files', p == null ? null : formatCount(p.files)),
                  _box(
                    'Folders',
                    p == null ? null : formatCount(p.directories),
                  ),
                  _box('Issues', p == null ? null : formatCount(p.issues)),
                  _box(
                    'Elapsed',
                    p == null ? null : formatDuration(p.elapsedMs),
                  ),
                ],
              ),
              if (p?.currentPath != null) ...[
                const SizedBox(height: 10),
                Text(
                  p!.currentPath!,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: t.textTheme.bodySmall?.copyWith(
                    color: t.colorScheme.onSurfaceVariant,
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _box(String label, String? value) => SizedBox(
    width: 150,
    child: Metric(label: label, value: value, unavailableReason: 'waiting…'),
  );
}
