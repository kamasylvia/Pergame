export default {
  dashboard: {
    cards: {
      totalNodes: 'Nodi totali',
      totalStorage: 'Spazio di archiviazione totale',
      totalUsers: 'Utenti totali',
    },
    charts: {
      nodesGrowth: 'Crescita dei nodi (12 mesi)',
      usersGrowth: 'Crescita degli utenti (12 mesi)',
    },
    description: 'Da questa dashboard puoi gestire gli utenti e le impostazioni del sito.',
    error: 'Impossibile caricare le statistiche',
    loading: 'Caricamento statistiche...',
    manageUsers: 'Gestisci utenti',
    title: 'Dashboard amministratore',
    top: {
      byNodes: 'Primi utenti per numero di nodi',
      byStorage: 'Primi utenti per utilizzo dello spazio',
      nodes: 'Nodi',
      storage: 'Spazio di archiviazione',
      user: 'Utente',
    },
  },

  instance: {
    disableSignup: 'Disattiva nuove registrazioni',
    disableSignupHint: 'La pagina di registrazione e la creazione pubblica di account sono bloccate. Gli admin possono comunque creare utenti.',
    saved: 'Impostazioni istanza salvate',
    title: 'Impostazioni istanza',
  },

  users: {
    headers: {
      action: 'Azione',
      createdAt: 'Creato il',
      email: 'Email',
      firstname: 'Nome',
      lastname: 'Cognome',
      name: 'Nome completo',
      role: 'Ruolo',
    },
    noUsers: 'Nessun utente trovato.',
    roleHint: 'Un solo admin: scegliere Admin trasferisce il ruolo dall’admin attuale.',
    roles: {
      admin: 'Amministratore',
      user: 'Utente',
    },
    title: 'Gestione utenti',
  },
};
