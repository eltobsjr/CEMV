#!/usr/bin/env python3
"""Invólucro do nome antigo da interface (até a 0.9): atalhos e scripts que ainda chamam este arquivo abrem a CEMV.
Será removido na 1.0. A interface de verdade está em cemv_gui.py."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cemv_gui import *  # noqa: E402,F401,F403
from cemv_gui import App  # noqa: E402

if __name__ == "__main__":
    sys.exit(App().run([a for a in sys.argv[:1]]))
