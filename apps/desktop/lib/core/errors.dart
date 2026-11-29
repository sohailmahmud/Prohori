/// User-facing text for an engine error.
String describeError(Object e) {
  final s = e.toString();
  const prefix = 'AnyhowException(';
  if (s.startsWith(prefix) && s.endsWith(')')) {
    return s.substring(prefix.length, s.length - 1).split('\n').first;
  }
  return s;
}
