//
//  library.ts
//  Swift Graph
//
//  Created by Fayrushin Tagir on 2026-12-29.
//

// These are reading paths through statements, including assignments and conditions.
export type LibraryStep = {
  id: string;
  title: string;
  detail: string;
  line: number;
  text: string;
  next: { to: string; condition?: string }[];
};

export type LibraryScenario = {
  id: string;
  title: string;
  summary: string;
  steps: LibraryStep[];
};

export const libraryFile = "Sources/Library/main.swift";

export const libraryScenarios: LibraryScenario[] = [
  {
    id: "favorites", title: "Добавление в избранное",
    summary: "Одна кнопка добавляет статью в избранное и убирает её оттуда.",
    steps: [
      {
        id: "save", title: "Вы нажимаете «Сохранить»",
        detail: "Кнопка передаёт название открытой статьи.",
        line: 15, text: "mutating func tapSave(_ title: String) {", next: [{ to: "check" }],
      },
      {
        id: "check", title: "Статья уже в избранном?",
        detail: "Приложение ищет название среди сохранённых статей.",
        line: 16, text: "if favorites.contains(title) {",
        next: [{ to: "add", condition: "Нет" }, { to: "remove", condition: "Да" }],
      },
      {
        id: "add", title: "Приложение добавляет статью",
        detail: "Название появляется в избранном.",
        line: 19, text: "favorites.insert(title)", next: [{ to: "icon" }],
      },
      {
        id: "remove", title: "Приложение убирает статью из избранного",
        detail: "Сама статья остаётся в библиотеке.",
        line: 17, text: "favorites.remove(title)", next: [{ to: "icon" }],
      },
      {
        id: "icon", title: "Значок обновляется",
        detail: "После добавления значок закрашен, после удаления виден только контур.",
        line: 21, text: "updateIcon(for: title)", next: [],
      },
    ],
  },
  {
    id: "search", title: "Поиск статьи", summary: "По первым буквам названия можно найти статью в библиотеке.",
    steps: [
      {
        id: "query", title: "Вы вводите «ЛУ»", detail: "Приложение получает текст запроса.",
        line: 28, text: "mutating func search(_ query: String) {", next: [{ to: "lower" }],
      },
      {
        id: "lower", title: "Приложение приводит запрос к нижнему регистру",
        detail: "«ЛУ» и «лу» дают одинаковый результат.",
        line: 29, text: "let term = query.lowercased()", next: [{ to: "filter" }],
      },
      {
        id: "filter", title: "В результатах остаётся «Луна»",
        detail: "Из трёх названий только «Луна» начинается с «лу».",
        line: 30, text: "results = titles.filter { $0.lowercased().hasPrefix(term) }", next: [],
      },
    ],
  },
  {
    id: "open", title: "Открытие статьи", summary: "Выбранная статья становится текущей.",
    steps: [
      {
        id: "select", title: "Вы выбираете первый результат", detail: "Приложение получает номер строки.",
        line: 33, text: "mutating func selectResult(at index: Int) {", next: [{ to: "title" }],
      },
      {
        id: "title", title: "Приложение находит название",
        detail: "После поиска «ЛУ» в первой строке стоит «Луна».",
        line: 34, text: "let title = results[index]", next: [{ to: "article" }],
      },
      {
        id: "article", title: "Текущая статья — «Луна»",
        detail: "Приложение запоминает выбор. Отрисовка страницы в пример не входит.",
        line: 35, text: "article = title", next: [],
      },
    ],
  },
];
