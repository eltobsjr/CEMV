# Comandos de verificação — app mobile

| O quê | Comando | Observação |
|---|---|---|
| testes de unidade e widget | `flutter test` | rápido; é o padrão da coluna Verificação |
| análise estática | `flutter analyze` | |
| integração no aparelho | `flutter test integration_test` | precisa de aparelho ou emulador: na spec, é passo manual quando não há um no CI |

Comandos que mudam o estado (`flutter pub get`, `flutter clean`, publicar na loja) não são verificação: rodam só com o sim de quem aprova.
