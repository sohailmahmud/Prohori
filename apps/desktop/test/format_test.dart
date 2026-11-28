import 'package:flutter_test/flutter_test.dart';
import 'package:prohori/core/format.dart';

void main() {
  test('formatBytes uses binary units', () {
    expect(formatBytes(0), '0 B');
    expect(formatBytes(1023), '1023 B');
    expect(formatBytes(1024), '1.00 KiB');
    expect(formatBytes(1536), '1.50 KiB');
    expect(formatBytes(150 * 1024 * 1024), '150 MiB');
    expect(formatBytes(5 * 1024 * 1024 * 1024), '5.00 GiB');
  });

  test('formatCount groups thousands', () {
    expect(formatCount(0), '0');
    expect(formatCount(999), '999');
    expect(formatCount(1000), '1,000');
    expect(formatCount(1234567), '1,234,567');
  });

  test('formatDuration', () {
    expect(formatDuration(250), '250 ms');
    expect(formatDuration(1500), '1.5 s');
    expect(formatDuration(125000), '2 min 5 s');
  });

  test('relativeTo strips the root prefix only at a separator', () {
    expect(relativeTo('/work', '/work/a/b'), 'a/b');
    expect(relativeTo('/work', '/work'), '.');
    expect(relativeTo('/work', '/workspace/x'), '/workspace/x');
    expect(relativeTo(r'C:\src', r'C:\src\app'), 'app');
  });

  test('countOf pluralises', () {
    expect(countOf(1, 'file'), '1 file');
    expect(countOf(0, 'file'), '0 files');
    expect(countOf(1200, 'file'), '1,200 files');
  });
}
