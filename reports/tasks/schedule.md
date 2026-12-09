<!-- schedule.md | Автор: ufalltag | Создан: 2026-12-09 -->

# Ежедневный запуск Swift Graph

На Mac зарегистрирован пользовательский LaunchAgent local.swift-graph.daily. Он запускает Codex в каталоге проекта в 11:00 по системному времени. При регистрации системная зона — Europe/Moscow. Команда использует автоматическое рассмотрение запросов доступа и правила из AGENTS.md.

Проверки 9 декабря: plutil подтвердил корректность plist, codex login status подтвердил вход, launchctl print gui/501/local.swift-graph.daily показал Hour = 11, Minute = 0 и runs = 0. Первый рабочий запуск ожидается 10 декабря. Журналы находятся в ~/Library/Logs/SwiftGraph/.
