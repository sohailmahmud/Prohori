/// Formatting helpers. Byte sizes use binary (IEC) units.
library;

String formatBytes(int bytes) {
  const units = ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB'];
  if (bytes < 1024) return '$bytes B';
  var value = bytes.toDouble();
  var unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit++;
  }
  final digits = value >= 100 ? 0 : (value >= 10 ? 1 : 2);
  return '${value.toStringAsFixed(digits)} ${units[unit]}';
}

String formatCount(int n) {
  final s = n.toString();
  final out = StringBuffer();
  for (var i = 0; i < s.length; i++) {
    if (i > 0 && (s.length - i) % 3 == 0) out.write(',');
    out.write(s[i]);
  }
  return out.toString();
}

String formatDuration(int ms) {
  if (ms < 1000) return '$ms ms';
  final d = Duration(milliseconds: ms);
  if (d.inMinutes < 1) return '${(ms / 1000).toStringAsFixed(1)} s';
  if (d.inHours < 1) return '${d.inMinutes} min ${d.inSeconds % 60} s';
  return '${d.inHours} h ${d.inMinutes % 60} min';
}

/// Local date-time for a UTC epoch-millisecond timestamp.
String formatTimestamp(int utcMs) {
  final t = DateTime.fromMillisecondsSinceEpoch(utcMs, isUtc: true).toLocal();
  String two(int v) => v.toString().padLeft(2, '0');
  return '${t.year}-${two(t.month)}-${two(t.day)} ${two(t.hour)}:${two(t.minute)}';
}

/// Path relative to [root] for display, or the full path if it is not inside.
String relativeTo(String root, String path) {
  if (path == root) return '.';
  final sep = root.endsWith('/') || root.endsWith(r'\') ? '' : _sepFor(root);
  final prefix = '$root$sep';
  return path.startsWith(prefix) ? path.substring(prefix.length) : path;
}

String _sepFor(String root) =>
    root.contains(r'\') && !root.contains('/') ? r'\' : '/';

/// `1 file`, `2 files`, `1,024 files`.
String countOf(int n, String singular, [String? plural]) =>
    '${formatCount(n)} ${n == 1 ? singular : (plural ?? '${singular}s')}';
