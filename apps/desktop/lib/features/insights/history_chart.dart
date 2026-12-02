import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/status.dart';
import '../../data/engine.dart';
import '../applications/classification_bar.dart';

/// One stacked bar per completed detection: bytes by classification.
/// Hover a bar for exact values; the legend and table carry the numbers too.
class HistoryChart extends StatelessWidget {
  const HistoryChart({super.key, required this.points, this.height = 160});

  final List<HistoryPointDto> points;
  final double height;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final muted = t.textTheme.bodySmall?.copyWith(
      color: t.colorScheme.onSurfaceVariant,
    );
    final maxTotal = points.fold<int>(
      0,
      (m, p) => p.totals.total > m ? p.totals.total : m,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(formatBytes(maxTotal), style: muted),
        const SizedBox(height: 4),
        SizedBox(
          height: height,
          child: DecoratedBox(
            decoration: BoxDecoration(
              border: Border(
                top: BorderSide(
                  color: t.colorScheme.outlineVariant.withValues(alpha: 0.5),
                ),
                bottom: BorderSide(color: t.colorScheme.outlineVariant),
              ),
            ),
            child: LayoutBuilder(
              builder: (context, c) {
                final slot = c.maxWidth / points.length;
                final barWidth = (slot - 4).clamp(2.0, 28.0);
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.end,
                  children: [
                    for (final p in points)
                      SizedBox(
                        width: slot,
                        height: height,
                        child: Tooltip(
                          message: _tooltip(p),
                          child: Align(
                            alignment: Alignment.bottomCenter,
                            child: _Bar(
                              point: p,
                              maxTotal: maxTotal,
                              width: barWidth,
                              height: height - 1,
                            ),
                          ),
                        ),
                      ),
                  ],
                );
              },
            ),
          ),
        ),
        const SizedBox(height: 4),
        Row(
          children: [
            Text(formatTimestamp(points.first.startedAtMs), style: muted),
            const Spacer(),
            Text(formatTimestamp(points.last.startedAtMs), style: muted),
          ],
        ),
        const SizedBox(height: 8),
        ClassificationLegend(
          values: {
            for (final c in classificationOrder)
              c: bytesFor(points.last.totals, c),
          },
        ),
      ],
    );
  }

  static String _tooltip(HistoryPointDto p) => [
    formatTimestamp(p.startedAtMs),
    'Total ${formatBytes(p.totals.total)}',
    for (final c in classificationOrder)
      '${classificationLabel(c)}: ${formatBytes(bytesFor(p.totals, c))}',
  ].join('\n');
}

class _Bar extends StatelessWidget {
  const _Bar({
    required this.point,
    required this.maxTotal,
    required this.width,
    required this.height,
  });
  final HistoryPointDto point;
  final int maxTotal;
  final double width;
  final double height;

  @override
  Widget build(BuildContext context) {
    if (maxTotal <= 0 || point.totals.total <= 0) {
      return const SizedBox.shrink();
    }
    // Bottom-up: Protected at the baseline. Column children are top-down, so reverse.
    final segments = [
      for (final c in classificationOrder)
        if (bytesFor(point.totals, c) > 0) c,
    ].reversed.toList();
    final full = height * point.totals.total / maxTotal;
    const gap = 2.0;
    final usable = (full - gap * (segments.length - 1)).clamp(
      0.0,
      double.infinity,
    );
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        for (final (i, c) in segments.indexed) ...[
          if (i > 0) const SizedBox(height: gap),
          Container(
            key: ValueKey('seg-${point.runId}-${c.name}'),
            width: width,
            height: (usable * bytesFor(point.totals, c) / point.totals.total)
                .clamp(1.0, double.infinity),
            decoration: BoxDecoration(
              color: classificationColor(context, c),
              borderRadius: i == 0
                  ? const BorderRadius.vertical(top: Radius.circular(4))
                  : null,
            ),
          ),
        ],
      ],
    );
  }
}
