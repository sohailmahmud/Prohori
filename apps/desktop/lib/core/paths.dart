import 'dart:io';

/// Display-only: replace the user's home directory prefix with `~`.
String tildePath(String path, {String? home}) {
  final h =
      home ??
      Platform.environment['HOME'] ??
      Platform.environment['USERPROFILE'];
  if (h == null || h.isEmpty) return path;
  if (path == h) return '~';
  for (final sep in ['/', r'\']) {
    if (path.startsWith('$h$sep')) {
      return '~$sep${path.substring(h.length + 1)}';
    }
  }
  return path;
}
