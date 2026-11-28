import 'package:material_ui/material_ui.dart';

import '../app/theme.dart';
import '../data/engine.dart';
import 'widgets/common.dart';

String statusLabel(ScanStatusDto s) => switch (s) {
  ScanStatusDto.running => 'Running',
  ScanStatusDto.completed => 'Completed',
  ScanStatusDto.cancelled => 'Cancelled (partial)',
  ScanStatusDto.failed => 'Failed',
  ScanStatusDto.interrupted => 'Interrupted',
};

Widget statusChip(BuildContext context, ScanStatusDto s) {
  final scheme = Theme.of(context).colorScheme;
  final color = switch (s) {
    ScanStatusDto.completed => scheme.primary,
    ScanStatusDto.running => scheme.secondary,
    ScanStatusDto.cancelled ||
    ScanStatusDto.interrupted => ProhoriColors.warning,
    ScanStatusDto.failed => scheme.error,
  };
  return StatusChip(label: statusLabel(s), color: color);
}

String issueLabel(IssueKindDto k) => switch (k) {
  IssueKindDto.permissionDenied => 'Permission denied',
  IssueKindDto.vanished => 'Disappeared during scan',
  IssueKindDto.mountBoundarySkipped => 'Other filesystem (not entered)',
  IssueKindDto.reparsePointSkipped => 'Junction / reparse point (not entered)',
  IssueKindDto.io => 'I/O error',
};
