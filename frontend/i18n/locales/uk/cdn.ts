export default {
  actions: {
    download: 'Скачати файл',
    upload: {
      idle: 'Завантажити',
      multiple: 'Завантажити {n} файл | Завантажити {n} файлів',
      progress: 'Завантаження {n} / {total}',
    },
  },

  appdrop: {
    addMore: 'Додати більше файлів',
    file: 'файл | файли',
    link: 'натисніть тут',
    max: 'Максимум {n} файлів',
    prompt: 'Перетягніть файл сюди або {link}, щоб вибрати',
    promptMobile: 'Торкніться, щоб вибрати файли з пристрою',
    promptPlural: 'Перетягніть файли сюди або {link}, щоб вибрати',
    removeFile: 'Видалити файл',
  },
  cache: {
    clear: "Очистити",
    limitMb: "Ліміт (МБ)",
    title: "Локальний кеш",
    usage: "{used} у {count} записах на пристрої",
  },
  dedupe: {
    done: "{migrated} перенесено, {saved} зекономлено",
    failed: "Помилка міграції",
    hint: "Перенести обʼєкти до blob за вмістом (економить на дублікатах).",
    run: "Запустити міграцію",
    running: "Міграція…",
    title: "Дедуплікація",
  },

  diagram: 'Редактор діаграм',

  edit: {
    description: 'Керуйте ресурсами та файлами на сервері. Ви можете редагувати метадані та видаляти файли.',
    title: 'Оновити файл',
  },

  imgbed: {
    chooseProvider: 'Select a provider',
    effectiveInstance: 'No personal override; using the instance image host.',
    effectiveNone: 'No image host configured.',
    effectivePersonal: 'Using your saved image host.',
    enabled: 'Enabled',
    failed: 'Не вдалося передати на хостинг зображень',
    hint: 'Необов’язковий хостинг для нових медіа; копіюйте наявні локальні або зовнішні медіа за потреби.',
    images: 'Зображення',
    import: 'Імпортувати зовнішні',
    imported: 'Імпортовано {n} посилань, оновлено {docs} документ(ів) ({failed} з помилками)',
    migrate: 'Копіювати локальні',
    migrated: 'Скопійовано {n} файл(ів) ({failed} з помилками)',
    needsResave: 'Ключ сервера змінено; збережіть налаштування хостингу зображень ще раз.',
    personalTitle: 'Personal image host',
    private: 'Приватні нотатки',
    provider: 'Provider',
    reset: 'Use instance default',
    resetDone: 'Personal image host removed',
    running: 'Обробка…',
    save: 'Save',
    saved: 'Image host saved',
    secretKept: '•••••• (keep stored)',
    testFirst: 'Пройди успішний тест вище, щоб розблокувати перенесення.',
    test: 'Test',
    transferHint: 'Скопіювати медіа «{name}» на твій імідж-хост.',
    transferTitle: 'Перенести на імідж-хост',
    tested: 'Test upload succeeded: {url}',
    title: 'Хостинг зображень',
    videos: 'Відео',
  },

  labels: {
    originalPath: 'Початковий шлях',
    path: 'Шлях',
  },

  meta: {
    shortTitle: 'CDN',
    title: 'Файловий менеджер',
  },

  notifications: {
    error: 'Не вдалося завантажити {file}: {error}',
    successMsg: '{n} файл завантажено успішно | {n} файлів завантажено успішно',
    successTitle: 'Завантаження завершено',
  },

  orphans: {
    deleteAll: 'Видалити все',
    deleted: 'Очищення завершено',
    deletedDetail: 'Видалено {count} об’єкт(ів), звільнено {size}',
    deleteFailed: 'Не вдалося видалити',
    found: '{count} невикористаних · {size}',
    hint: 'Перевіряє збережені об’єкти, на які не посилається жоден документ (залишки невдалих імпортів або перерваних завантажень).',
    loading: 'Завантаження…',
    missing: 'Байти файлу відсутні у сховищі; видаліть цей осиротілий об’єкт.',
    none: 'Нічого зайвого — сховище відповідає документам.',
    preview: 'Перегляд',
    scan: 'Перевірити',
    scanFailed: 'Не вдалося перевірити',
    scanning: 'Перевірка…',
    title: 'Невикористані файли',
  },

  page: {
    empty: 'Поки що файли не завантажено.',
  },
  preview: {
    title: 'Попередній перегляд',
    unavailable: 'Попередній перегляд недоступний для цього типу файлу',
  },
  storageUsed: "Використаний обсяг пам'яті",
  unlimited: "Безліміт",
};
