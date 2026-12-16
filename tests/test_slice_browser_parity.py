"""Compare real Canvas and WebGL sampling for a synthetic Scene slice."""
from __future__ import annotations

import base64
import os
import subprocess
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
TARGET = 'wasm32-unknown-unknown'
ORIGIN = 'http://scene-parity.test'


def build_wasm(repository: Path, target_dir: Path, *target: str) -> None:
    subprocess.run(
        ['cargo', 'build', '--offline', '--locked', '--release', '--target', TARGET,
         '--target-dir', str(target_dir), *target],
        cwd=repository, check=True,
    )


class SliceBrowserParity(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        try:
            from playwright.sync_api import sync_playwright
        except ModuleNotFoundError as error:
            if error.name != 'playwright':
                raise
            raise unittest.SkipTest('Playwright is unavailable') from error

        api = sync_playwright().start()
        cls.addClassCleanup(api.stop)
        override = os.environ.get('TEST_CHROMIUM_PATH')
        executable = Path(override or api.chromium.executable_path).expanduser()
        if override and not executable.is_file():
            raise ValueError('TEST_CHROMIUM_PATH does not point to a file')
        if not executable.is_file():
            raise unittest.SkipTest('Playwright Chromium is unavailable')

        workspace = tempfile.TemporaryDirectory(prefix='scene-browser-parity-')
        cls.addClassCleanup(workspace.cleanup)
        tmp_path = Path(workspace.name)
        client = ROOT / 'Client'
        tools = ROOT / 'Tools'
        client_target = tmp_path / 'client-target'
        tools_target = tmp_path / 'tools-target'
        build_wasm(client, client_target, '--lib')
        build_wasm(tools, tools_target, '--bin', 'scene-preview-clock')
        subprocess.run(
            ['wasm-bindgen', '--target', 'web', '--no-typescript', '--out-dir', str(tmp_path),
             str(client_target / TARGET / 'release' / 'reorsg_client.wasm')],
            check=True,
        )
        preview_wasm = tools_target / TARGET / 'release' / 'scene-preview-clock.wasm'
        cls.encoded = base64.b64encode(preview_wasm.read_bytes()).decode('ascii')
        editor = (tools / 'web/scene_editor.js').read_text(encoding='utf-8')
        marker = 'return {render,reset,readEntries,'
        if editor.count(marker) != 1:
            raise ValueError('Scene editor did not expose the expected preview adapter')
        cls.editor = editor.replace(marker, 'return {windowRaster,render,reset,readEntries,')

        cls.assets = {
            '/wasm/reorsg_client.js': (tmp_path / 'reorsg_client.js', 'text/javascript'),
            '/wasm/reorsg_client_bg.wasm': (tmp_path / 'reorsg_client_bg.wasm', 'application/wasm'),
            **{f'/web/{name}': (client / 'web' / name, 'text/javascript') for name in (
                'graphics/webgl-renderer.js', 'graphics/scene-geometry.js', 'shared/rust-core.js',
            )},
        }
        cls.browser = api.chromium.launch(headless=True, executable_path=str(executable.resolve()))
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        self.page = self.browser.new_page(viewport={'width': 1280, 'height': 720}, device_scale_factor=1)
        self.addCleanup(self.page.close)
        self.page.route(ORIGIN + '/**', self.serve)
        self.page.goto(ORIGIN + '/')
        if not self.page.evaluate("Boolean(document.createElement('canvas').getContext('webgl2'))"):
            self.skipTest('Chromium has no WebGL 2 context')
        self.page.evaluate('encoded => { window.__SCENE_PREVIEW_WASM_B64__ = encoded; }', self.encoded)
        self.page.add_script_tag(content=self.editor)

    def serve(self, route):
        path = route.request.url.removeprefix(ORIGIN)
        if path == '/':
            route.fulfill(
                content_type='text/html',
                body='<body style="margin:0"><canvas id="game" style="width:1280px;height:720px"></canvas>',
            )
        elif path in self.assets:
            file, mime = self.assets[path]
            route.fulfill(content_type=mime, body=file.read_bytes())
        else:
            route.abort()

    def check_three_slice(self, *, vertical):
        page = self.page
        result = page.evaluate("""async vertical => {
          const wasm = await import('/wasm/reorsg_client.js');
          await wasm.default();
          const {setRustCore} = await import('/web/shared/rust-core.js');
          const {windowGeometry} = await import('/web/graphics/scene-geometry.js');
          const {WebGLRenderer} = await import('/web/graphics/webgl-renderer.js');
          setRustCore(wasm);
          const source = document.createElement('canvas');
          source.width = vertical ? 1 : 4;
          source.height = vertical ? 4 : 1;
          source.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray([
            255,0,0,255, 0,255,0,255, 255,255,0,255, 0,0,255,255,
          ]), source.width, source.height), 0, 0);
          const record = {file:'./assets/window/synthetic.png', alpha:'source',
            px:0, py:0, rotate:0, sx:1, sy:1,
            size:vertical?{width:8,height:12}:{width:12,height:8},
            slice:vertical?{left:0,right:0,top:1,bottom:1}:{left:1,right:1,top:0,bottom:0},
            slice_mode:vertical?'vertical':'horizontal', fill:'stretch'};
          const raster = SceneStudio.windowRaster(record,{image:source,width:source.width,height:source.height});
          const renderer = new WebGLRenderer(document.querySelector('#game'));
          const geometry = windowGeometry(source, record);
          renderer.setNodes([{image:source,geometry,matrix:[1,0,0,1,0,0]}]);
          const webgl = renderer.gl;
          const canvas = raster.getContext('2d');
          // Sample along the 12px axis at the center of the unsliced axis.
          const offsets = [0,5,6,11];
          return {
            size:[raster.width,raster.height,geometry.width,geometry.height],
            canvas:offsets.map(i=>Array.from(canvas.getImageData(vertical?4:i,vertical?i:4,1,1).data)),
            webgl:offsets.map(i=>{
              const sample = new Uint8Array(4);
              webgl.readPixels(vertical?640:634+i,vertical?365-i:359,1,1,webgl.RGBA,webgl.UNSIGNED_BYTE,sample);
              return Array.from(sample);
            }),
          };
        }""", vertical)

        expected_size = [8, 12] if vertical else [12, 8]
        self.assertEqual(result['size'], expected_size * 2)
        # Interior pixels interpolate between green and yellow at weights 0.4 and 0.6.
        expected = [[255, 0, 0, 255], [102, 255, 0, 255], [153, 255, 0, 255], [0, 0, 255, 255]]
        for index, target in enumerate(expected):
            for channel in range(4):
                self.assertLessEqual(abs(result['canvas'][index][channel] - target[channel]), 2, result)
                self.assertLessEqual(abs(result['webgl'][index][channel] - target[channel]), 2, result)

    def test_horizontal_slice(self):
        self.check_three_slice(vertical=False)

    def test_vertical_slice(self):
        self.check_three_slice(vertical=True)


if __name__ == '__main__':
    unittest.main()
