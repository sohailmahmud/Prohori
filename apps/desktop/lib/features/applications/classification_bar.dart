import 'package:material_ui/material_ui.dart';

import '../../core/format.dart';
import '../../core/status.dart';
import '../../data/engine.dart';

const _order = [
  ClassificationDto.protected,
  ClassificationDto.unknown,
  ClassificationDto.reviewRequired,
  ClassificationDto.verifiedDisposable,
];

int bytesFor(ClassificationTotalsDto t, ClassificationDto c) => switch (c) {
  ClassificationDto.protected => t.protected,
  ClassificationDto.unknown => t.unknown,
  ClassificationDto.reviewRequired => t.reviewRequired,
  ClassificationDto.verifiedDisposable => t.verifiedDisposable,
};

/// Stacked bar of bytes per classification, with a legend.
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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          label: _order
              .map(
                (c) =>
                    '${classificationLabel(c)} ${formatBytes(bytesFor(totals, c))}',
              )
              .join(', '),
          excludeSemantics: true,
          child: ClipRRect(
            borderRadius: BorderRadius.circular(3),
            child: SizedBox(
              width: double.infinity,
              height: 8,
              child: total <= 0
                  ? ColoredBox(color: t.colorScheme.surfaceContainerHigh)
                  : Row(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        for (final c in _order)
                          if (bytesFor(totals, c) > 0)
                            Expanded(
                              flex: ((bytesFor(totals, c) / total) * 1000)
                                  .ceil(),
                              child: ColoredBox(
                                color: classificationColor(context, c),
                              ),
                            ),
                      ],
                    ),
            ),
          ),
        ),
        if (showLegend) ...[
          const SizedBox(height: 8),
          Wrap(
            spacing: 16,
            runSpacing: 4,
            children: [
              for (final c in _order)
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Container(
                      width: 10,
                      height: 10,
                      color: classificationColor(context, c),
                    ),
                    const SizedBox(width: 6),
                    Text(
                      '${classificationLabel(c)} ${formatBytes(bytesFor(totals, c))}',
                      style: t.textTheme.bodySmall,
                    ),
                  ],
                ),
            ],
          ),
        ],
      ],
    );
  }
}
