import 'package:material_ui/material_ui.dart';

import 'app/app.dart';
import 'app/licenses.dart';
import 'data/rust_engine.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  registerBundledLicenses();
  try {
    final engine = await RustEngine.start();
    runApp(ProhoriApp(engine: engine));
  } catch (e) {
    runApp(StartupErrorApp(error: e.toString()));
  }
}
