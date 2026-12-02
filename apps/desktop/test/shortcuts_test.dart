import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:prohori/app/app.dart';

import 'fake_engine.dart';

// Tests run as a non-Apple platform, so the modifier is Ctrl (⌘ on macOS).
Future<void> press(WidgetTester t, LogicalKeyboardKey key) async {
  await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
  await t.sendKeyEvent(key);
  await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
  await t.pumpAndSettle();
}

void main() {
  testWidgets('number shortcuts open sections; comma opens Settings', (
    t,
  ) async {
    t.view.physicalSize = const Size(1440, 1000);
    t.view.devicePixelRatio = 1.0;
    addTearDown(t.view.reset);
    await t.pumpWidget(ProhoriApp(engine: FakeEngine()));
    await t.pumpAndSettle();

    await press(t, LogicalKeyboardKey.digit3);
    expect(find.text('Storage Explorer'), findsOneWidget);
    await press(t, LogicalKeyboardKey.digit5);
    expect(find.text('Quarantine is empty'), findsOneWidget);
    await press(t, LogicalKeyboardKey.comma);
    expect(find.text('Diagnostics'), findsOneWidget);
    await press(t, LogicalKeyboardKey.digit1);
    expect(find.text('Recent scans'), findsOneWidget);
  });
}
