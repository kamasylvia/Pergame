export default {
  dashboard: {
    cards: {
      totalNodes: '전체 노드 수',
      totalStorage: '전체 저장 용량',
      totalUsers: '전체 사용자 수',
    },
    charts: {
      nodesGrowth: '노드 증가 추이 (12개월)',
      usersGrowth: '사용자 증가 추이 (12개월)',
    },
    description: '이 대시보드에서 사이트 사용자와 설정을 관리할 수 있습니다.',
    error: '통계를 불러올 수 없습니다',
    loading: '통계를 불러오는 중...',
    manageUsers: '사용자 관리',
    title: '관리자 대시보드',
    top: {
      byNodes: '노드 수 기준 상위 사용자',
      byStorage: '저장 용량 기준 상위 사용자',
      nodes: '노드',
      storage: '저장 용량',
      user: '사용자',
    },
  },

  instance: {
    disableSignup: '새 사용자 등록 비활성화',
    disableSignupHint: '가입 페이지와 공개 계정 생성이 차단됩니다. 관리자는 계속 사용자를 만들 수 있습니다.',
    saved: '인스턴스 설정이 저장되었습니다',
    title: '인스턴스 설정',
  },

  users: {
    headers: {
      action: '작업',
      createdAt: '생성일',
      email: '이메일',
      firstname: '이름',
      lastname: '성',
      name: '이름',
      role: '역할',
    },
    noUsers: '사용자가 없습니다.',
    roleHint: '관리자는 한 명뿐입니다. Admin을 선택하면 현재 관리자에게서 역할이 이전됩니다.',
    roles: {
      admin: '관리자',
      user: '사용자',
    },
    title: '사용자 관리',
  },
};
