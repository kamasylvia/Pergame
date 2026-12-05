export default {
  dashboard: {
    cards: {
      totalNodes: 'Total de nodes',
      totalStorage: 'Stockage total',
      totalUsers: 'Total utilisateurs',
    },
    charts: {
      nodesGrowth: 'Evolution des nodes (12 mois)',
      usersGrowth: 'Evolution des utilisateurs (12 mois)',
    },
    description: 'Depuis ce tableau de bord, vous pouvez gérer les utilisateurs et les paramètres du site.',
    error: 'Impossible de charger les statistiques',
    loading: 'Chargement des statistiques...',
    manageUsers: 'Gérer les utilisateurs',
    title: 'Tableau de bord admin',
    top: {
      byNodes: 'Top utilisateurs par nombre de nodes',
      byStorage: 'Top utilisateurs par usage de stockage',
      nodes: 'Nodes',
      storage: 'Stockage',
      user: 'Utilisateur',
    },
  },

  instance: {
    disableSignup: 'Désactiver les nouvelles inscriptions',
    disableSignupHint: "La page d'inscription et la création publique de comptes sont bloquées. Les admins peuvent toujours créer des utilisateurs.",
    saved: "Paramètres de l'instance enregistrés",
    title: "Paramètres de l'instance",
  },

  users: {
    headers: {
      action: 'Action',
      createdAt: 'Créé le',
      email: 'Email',
      firstname: 'Prénom',
      lastname: 'Nom de famille',
      name: 'Nom',
      role: 'Rôle',
    },
    noUsers: 'Aucun utilisateur trouvé.',
    roleHint: 'Un seul admin : choisir Admin transfère le rôle depuis l’admin actuel.',
    roles: {
      admin: 'Admin',
      user: 'Utilisateur',
    },
    title: 'Gestion des utilisateurs',
  },
};
