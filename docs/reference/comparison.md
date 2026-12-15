<!--
  comparison.md
  Swift Graph

  Created by Fayrushin Tagir on 2026-12-15.
-->

# 9.2 Протокол до получения ответов

Wikipedia dfec36ca8bb4656dffb16ec4ab781987478d087a, снимок 9.1.
Codex gpt-5.6-luna через ChatGPT. Каждый запрос в новой беседе.
Для каждого сценария сначала краткое описание через MCP, затем вопрос
с этим описанием и MCP, отдельно тот же вопрос с полными файлами без MCP.
Без подсказок из эталонов. Одна попытка на ответ. Сбой транспорта учитывать
отдельно. Сохранять последний total каждой беседы. Лимиты общие для аккаунта.

## Вопросы

S1 | Как из openArticle в SearchResultsViewController обычный результат поиска доходит до ArticleCoordinator.start? Укажи развилки, привязку обработчика и запасной путь при неудаче LinkCoordinator.start.
S2 | Как кнопка очистки истории чтения в SearchViewController приводит к изменению хранилища и списка? Что произойдёт при отмене, ошибке основной операции и ошибке первой фоновой операции?

## Эталон

За каждый пункт 1 балл при полном верном утверждении без противоречий,
иначе 0. Последний балл за две проверяемые ссылки на разные места вызова
с файлом и верной строкой. Одинаковая шкала 0–6. Лишние неподтверждённые
утверждения отметить отдельно. Баллы за описания не начислять.

### S1

1. ResultsList 101–106, else семантической ветви вызывает articleTappedAction.
2. SearchViewController 130,149, обработчик установлен на созданном vc.
3. Строки 150–154, guard self, dataStore и навигации, при customAction вызывается он.
4. Строки 156–164 и LinkCoordinator 47–58, обычная ветка запускает LinkCoordinator, case .article запускает ArticleCoordinator.
5. Строки 164–165, при false вызывается navigate(to: articleURL).
6. Две ссылки.

### S2

1. SearchViewController 119–123,604–614, селектор deleteButtonPressed, подтверждение вызывает deleteAll, отмена без обработчика.
2. Строки 621–624, guard dataStore, clearReadHistory и только при успехе sections = [].
3. NSManagedObjectContext+History 5–19,44–48, пакет до 500, сброс viewedDate и сохранение, повторная выборка.
4. SearchViewController 625–628, showError и всё равно Task.
5. Строки 630–638, ошибка очистки просмотров журналируется, попытка очистить персонализацию readingHistory продолжается.
6. Две ссылки.

Широкий контекст S1 включает SearchResultsViewController+ResultsList,
SearchViewController, LinkCoordinator и ArticleCoordinator. Для S2 берём
SearchViewController, NSManagedObjectContext+History, WMFHistoryViewModel,
UIViewController+WMFAlerts, WMFPageViewsDataController и WMFYearInReviewDataController.
