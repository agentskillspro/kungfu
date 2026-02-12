import { createRouter, createWebHistory } from 'vue-router'

const routes = [
  // Dashboard (new home)
  {
    path: '/',
    name: 'dashboard',
    component: () => import('../views/DashboardView.vue'),
    meta: { title: 'Dashboard' },
  },

  // Skills routes
  {
    path: '/skills',
    name: 'skills-list',
    component: () => import('../views/SkillsListView.vue'),
    meta: { title: 'Skills' },
  },
  {
    path: '/skills/new',
    name: 'skill-create',
    component: () => import('../views/SkillCreateView.vue'),
    meta: { title: 'Create Skill' },
  },
  {
    path: '/skills/:name',
    name: 'skill-detail',
    component: () => import('../views/SkillDetailView.vue'),
    props: true,
    meta: { title: 'Skill Details' },
  },
  {
    path: '/skills/:name/edit',
    name: 'skill-edit',
    component: () => import('../views/SkillEditView.vue'),
    props: true,
    meta: { title: 'Edit Skill' },
  },

  // Agent directories (skill discovery)
  {
    path: '/agents',
    name: 'agents-list',
    component: () => import('../views/AgentsListView.vue'),
    meta: { title: 'Agent Directories' },
  },

  // Package manager
  {
    path: '/packages',
    name: 'packages',
    component: () => import('../views/PackagesView.vue'),
    meta: { title: 'Package Manager' },
  },

  // Security scanner
  {
    path: '/security',
    name: 'security',
    component: () => import('../views/SecurityView.vue'),
    meta: { title: 'Security Scanner' },
  },

  // Audit log
  {
    path: '/audit',
    name: 'audit',
    component: () => import('../views/AuditView.vue'),
    meta: { title: 'Audit Log' },
  },

  // 404
  {
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('../views/NotFoundView.vue'),
    meta: { title: '404' },
  },
]

export const router = createRouter({
  history: createWebHistory('/ui/'),
  routes,
})

// Update document title on navigation
router.beforeEach((to) => {
  document.title = `${to.meta.title || 'KungFu'} | KungFu`
})
