export default {
  actions: {
    download: 'Scarica file',
    upload: {
      idle: 'Carica',
      multiple: 'Carica {n} file | Carica {n} file',
      progress: 'Caricamento in corso {n} / {total}',
    },
  },

  appdrop: {
    addMore: 'Aggiungi altri file',
    file: 'file | files',
    link: 'clicca qui',
    max: 'Massimo {n} file',
    prompt: 'Trascina e rilascia il tuo file qui o {link} per selezionarlo',
    promptMobile: 'Tocca per selezionare i file dal tuo dispositivo',
    promptPlural: 'Trascina e rilascia i tuoi file qui o {link} per selezionarli',
    removeFile: 'Rimuovi file',
  },
  cache: {
    clear: 'Svuota',
    limitMb: 'Limite (MB)',
    title: 'Cache locale',
    usage: '{used} in {count} voci su questo dispositivo',
  },
  dedupe: {
    done: '{migrated} migrati, {saved} risparmiati',
    failed: 'Migrazione fallita',
    hint: 'Sposta gli oggetti legacy nei blob indirizzati per contenuto (risparmia sui duplicati).',
    run: 'Avvia migrazione',
    running: 'Migrazione…',
    title: 'Deduplicazione',
  },

  diagram: 'Editor di diagrammi',

  edit: {
    description: 'Gestisci le risorse e i file sul server. Puoi modificare i metadati ed eliminare i file.',
    title: 'Aggiorna file',
  },

  imgbed: {
    chooseProvider: 'Select a provider',
    effectiveInstance: 'No personal override; using the instance image host.',
    effectiveNone: 'No image host configured.',
    effectivePersonal: 'Using your saved image host.',
    enabled: 'Enabled',
    failed: 'Trasferimento verso l’hosting immagini non riuscito',
    hint: 'Hosting immagini opzionale per i nuovi media; copia i media locali o esterni esistenti su richiesta.',
    images: 'Immagini',
    import: 'Importa esterni',
    imported: '{n} link importati, {docs} documenti aggiornati ({failed} non riusciti)',
    migrate: 'Copia locale',
    migrated: '{n} file copiati ({failed} non riusciti)',
    needsResave: 'Chiave server modificata; salva di nuovo l’image host.',
    personalTitle: 'Personal image host',
    private: 'Note private',
    provider: 'Provider',
    reset: 'Use instance default',
    resetDone: 'Personal image host removed',
    running: 'Elaborazione…',
    save: 'Save',
    saved: 'Image host saved',
    secretKept: '•••••• (keep stored)',
    testFirst: 'Esegui un test riuscito qui sopra per sbloccare i trasferimenti.',
    test: 'Test',
    transferHint: 'Copia i media di "{name}" sul tuo host immagini.',
    transferTitle: 'Trasferisci su host immagini',
    tested: 'Test upload succeeded: {url}',
    title: 'Hosting immagini',
    videos: 'Video',
  },

  labels: {
    originalPath: 'Percorso originale',
    path: 'Percorso',
  },

  meta: {
    shortTitle: 'CDN',
    title: 'Gestione file',
  },

  notifications: {
    error: 'Caricamento fallito per {file}: {error}',
    successMsg: '{n} file caricato con successo | {n} file caricati con successo',
    successTitle: 'Caricamento completato',
  },

  orphans: {
    deleteAll: 'Elimina tutto',
    deleted: 'Pulizia completata',
    deletedDetail: '{count} oggetto/i rimossi, {size} liberati',
    deleteFailed: 'Eliminazione non riuscita',
    found: '{count} inutilizzati · {size}',
    hint: 'Cerca oggetti memorizzati che nessun documento referenzia (residui di import falliti o caricamenti interrotti).',
    loading: 'Caricamento…',
    missing: 'I byte del file mancano dallo storage; elimina questo orfano.',
    none: 'Niente di inutilizzato — lo spazio corrisponde ai documenti.',
    preview: 'Anteprima',
    scan: 'Controlla',
    scanFailed: 'Controllo non riuscito',
    scanning: 'Controllo…',
    title: 'File inutilizzati',
  },

  page: {
    empty: 'Nessun file ancora caricato.',
  },
  preview: {
    title: 'Anteprima',
    unavailable: 'Anteprima non disponibile per questo tipo di file',
  },
  storageUsed: 'Spazio utilizzato',
  unlimited: 'Illimitato',
};
