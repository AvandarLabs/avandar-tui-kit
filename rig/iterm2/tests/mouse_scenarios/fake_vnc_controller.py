"""A stand-in vncdotool install for tests of the persistent VNC bridge."""
from pathlib import Path
import sys
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from driver.tart_vm import VncEndpoint


def create_fake_vnc_controller(root, api_source, env):
    """Writes a `vncdotool` package whose `api` module is `api_source`, plus a
    `vncdo` launcher for this interpreter, under `root`.

    Returns the VNC controller stand-in a `PersistentLabVnc` wraps, for tests
    that run the real bridge against a scripted client. `env` is the bridge
    child's environment and must put `root` on its `PYTHONPATH`.
    """
    package = Path(root) / 'vncdotool'
    package.mkdir()
    (package / '__init__.py').write_text('')
    (package / 'api.py').write_text(api_source)
    launcher = Path(root) / 'vncdo'
    launcher.write_text('#!' + sys.executable + '\n')
    return mock.Mock(vncdo_bin=str(launcher), endpoint=VncEndpoint('localhost', 5900, 'test'), env=env)
