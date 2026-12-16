"""Teste opcional da UI com ponte real, Chrome e projetos gerados em HOME temporário."""
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import tempfile

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]


def validar(page, url):
    erros = []
    page.on("pageerror", lambda e: erros.append(str(e)))
    page.set_default_timeout(8000)
    page.goto(url)
    page.wait_for_selector("#topo select")
    for passo in range(1, 7):  # primeira abertura: percorre os passos sem marcar nada
        page.wait_for_selector(f"text=Passo {passo} de 7")
        page.get_by_role("button", name="Continuar").click()
    page.wait_for_selector("text=Passo 7 de 7")
    page.get_by_role("button", name="Começar a usar").click()
    page.wait_for_selector('[data-tela="inicio"][aria-current="page"]')
    nav = page.locator("#nav button")
    assert nav.count() == 12
    for largura, altura, escala in [(1920, 1080, 1), (1366, 768, 1), (900, 600, 1), (900, 600, 1.5)]:
        page.set_viewport_size(dict(width=largura, height=altura))
        page.evaluate("n => document.body.style.zoom = n", escala)
        assert page.evaluate("document.body.getBoundingClientRect().width <= innerWidth + 1")
        for item in nav.all():
            item.click()
            page.wait_for_selector('#principal:not([aria-busy]) > *')
            assert item.get_attribute("aria-current") == "page"
            if item.get_attribute("data-tela") == "ajustes":
                assert "CEMV " + json.loads((ROOT / "tauri.conf.json").read_text())["version"] in page.locator("main").inner_text()
            assert "Não consegui abrir" not in page.locator("main").inner_text()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            assert page.evaluate("document.querySelector('#topo').getBoundingClientRect().right <= innerWidth+1")
            sem_nome = page.evaluate("""() => [...document.querySelectorAll('input,textarea,select,button')]
              .filter(x=>x.offsetWidth && !x.labels?.length && !x.innerText.trim() &&
                !x.getAttribute('aria-label') && !x.getAttribute('aria-labelledby') && !x.title)
              .map(x=>x.outerHTML.slice(0,120))""")
            assert not sem_nome, (item.inner_text(), sem_nome)
        print(largura, altura, escala, '12 telas')
    nav.first.focus()
    page.keyboard.press("Control+k")
    campo = page.get_by_role("combobox", name="Buscar comando")
    campo.wait_for()
    page.keyboard.press("ArrowDown")
    assert campo.get_attribute("aria-activedescendant") == "comando-1"
    page.keyboard.press("Escape")
    assert nav.first.evaluate("x => document.activeElement === x")
    page.keyboard.press("Alt+2")
    page.wait_for_selector('[data-tela="perguntar"][aria-current="page"]')
    assert not erros, erros


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as tmp, sync_playwright() as pw:
        home = Path(tmp) / "target/demo/home"
        home.mkdir(parents=True)
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            porta = s.getsockname()[1]
        env = dict(HOME=str(home), PATH="/usr/bin:/bin", CEMV_DADOS=tmp,
                   CEMV_XMEM_DB=tmp + "/x.db", CEMV_PONTE_PORTA=str(porta),
                   GIT_CEILING_DIRECTORIES=str(home))
        subprocess.run(["python3", "-I", ROOT / "dev/projetos.py", home, ROOT / "target/release/cemv"],
                       env=env, check=True)
        ponte = subprocess.Popen([ROOT / "target/debug/examples/ponte"], env=env)
        try:
            browser = pw.chromium.launch(executable_path=os.environ.get("CHROME") or shutil.which("google-chrome"))
            assert ponte.poll() is None
            validar(browser.new_page(), f"http://127.0.0.1:{porta}")
            browser.close()
        finally:
            ponte.terminate()
            ponte.wait(timeout=5)
