import { ref, computed, readonly } from 'vue'
import { skillsApi } from '../api/skills'
import type { SkillMetadata, SkillDetails, CreateSkillPayload, UpdateContentPayload } from '../types/skill'

const skills = ref<SkillMetadata[]>([])
const loading = ref(false)
const error = ref<string | null>(null)
const searchQuery = ref('')

export function useSkills() {
  const filteredSkills = computed(() => {
    if (!searchQuery.value) return skills.value
    const q = searchQuery.value.toLowerCase()
    return skills.value.filter(
      (s) =>
        s.name.toLowerCase().includes(q) ||
        s.description.toLowerCase().includes(q)
    )
  })

  async function fetchSkills() {
    loading.value = true
    error.value = null
    try {
      skills.value = await skillsApi.list()
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to fetch skills'
    } finally {
      loading.value = false
    }
  }

  async function getSkillDetails(name: string): Promise<SkillDetails | null> {
    try {
      return await skillsApi.get(name)
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to fetch skill details'
      return null
    }
  }

  async function createSkill(payload: CreateSkillPayload): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await skillsApi.create(payload)
      await fetchSkills()
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to create skill'
      return false
    } finally {
      loading.value = false
    }
  }

  async function updateSkillContent(name: string, payload: UpdateContentPayload): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await skillsApi.updateContent(name, payload)
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to update skill'
      return false
    } finally {
      loading.value = false
    }
  }

  async function deleteSkill(name: string): Promise<boolean> {
    loading.value = true
    error.value = null
    try {
      await skillsApi.delete(name)
      await fetchSkills()
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'Failed to delete skill'
      return false
    } finally {
      loading.value = false
    }
  }

  return {
    skills: readonly(skills),
    filteredSkills,
    loading: readonly(loading),
    error: readonly(error),
    searchQuery,
    fetchSkills,
    getSkillDetails,
    createSkill,
    updateSkillContent,
    deleteSkill,
  }
}
