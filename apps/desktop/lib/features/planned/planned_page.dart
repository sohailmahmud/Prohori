import 'package:material_ui/material_ui.dart';

import '../../core/widgets/common.dart';

/// Honest placeholder for a module that is not implemented yet.
class PlannedPage extends StatelessWidget {
  const PlannedPage({
    super.key,
    required this.title,
    required this.phase,
    required this.description,
    required this.icon,
  });

  final String title;
  final String phase;
  final String description;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SectionHeader(title),
          Expanded(
            child: EmptyState(
              icon: icon,
              title: 'Planned for $phase',
              body: description,
            ),
          ),
        ],
      ),
    );
  }
}
