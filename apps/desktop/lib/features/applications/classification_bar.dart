import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/status.dart';
import '../../data/engine.dart';

int bytesFor(ClassificationTotalsDto t, ClassificationDto c) => switch (c) {
  ClassificationDto.protected => t.protected,
  ClassificationDto.unknown => t.unknown,
  ClassificationDto.reviewRequired => t.reviewRequired,
  ClassificationDto.verifiedDisposable => t.verifiedDisposable,
};

/// Stacked bar of bytes per classification, with a legend that carries the values.
class ClassificationBar extends StatelessWidget {
  const ClassificationBar({
    super.key,
    required this.totals,
    this.showLegend = true,
  });

  final ClassificationTotalsDto totals;
  final bool showLegend;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    final total = totals.total;
    final present = [
      for (final c in classificationOrder)
        if (bytesFor(totals, c) > 0) c,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          label: classificationOrder
              .map(
                (c) =>
                    '${classificationLabel(c)} ${formatBytes(bytesFor(totals, c))}',
              )
              .join(', '),
          excludeSemantics: true,
          child: SizedBox(
            width: double.infinity,
            height: 8,
            child: total <= 0
                ? DecoratedBox(
                    decoration: BoxDecoration(
                      color: t.colorScheme.surfaceContainerHigh,
                      borderRadius: BorderRadius.circular(4),
                    ),
                  )
                : Row(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      for (final (i, c) in present.indexed) ...[
                        // 2px surface gap between segments.
                        if (i > 0) const SizedBox(width: 2),
                        Expanded(
                          flex: ((bytesFor(totals, c) / total) * 1000).ceil(),
                          child: ColoredBox(
                            color: classificationColor(context, c),
                          ),
                        ),
                      ],
                    ],
                  ),
          ),
        ),
        if (showLegend) ...[
          const SizedBox(height: 8),
          ClassificationLegend(
            values: {
              for (final c in classificationOrder) c: bytesFor(totals, c),
            },
          ),
        ],
      ],
    );
  }
}

class ClassificationLegend extends StatelessWidget {
  const ClassificationLegend({super.key, required this.values});
  final Map<ClassificationDto, int> values;

  @override
  Widget build(BuildContext context) {
    final t = Theme.of(context);
    return Wrap(
      spacing: 16,
      runSpacing: 4,
      children: [
        for (final c in classificationOrder)
          Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 10,
                height: 10,
                decoration: BoxDecoration(
                  color: classificationColor(context, c),
                  borderRadius: BorderRadius.circular(2),
                ),
              ),
              const SizedBox(width: 6),
              Text(
                '${classificationLabel(c)} ${formatBytes(values[c] ?? 0)}',
                style: t.textTheme.bodySmall,
              ),
            ],
          ),
      ],
    );
  }
}
