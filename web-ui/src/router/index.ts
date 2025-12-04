import { createRouter, createWebHistory } from 'vue-router'

const routes = [
  {
    path: '/',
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
  document.title = `${to.meta.title || 'OpenSkills'} | OpenSkills`
})
