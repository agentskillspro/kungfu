<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { useSkills } from '../composables/useSkills'
import SkillCard from '../components/skill/SkillCard.vue'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import EmptyState from '../components/common/EmptyState.vue'
import BaseModal from '../components/common/BaseModal.vue'

const router = useRouter()
const { filteredSkills, loading, error, fetchSkills, deleteSkill } = useSkills()

const deleteModalOpen = ref(false)
const skillToDelete = ref<string | null>(null)
const deleting = ref(false)

onMounted(() => {
  fetchSkills()
})

function handleView(name: string) {
  router.push(`/skills/${name}`)
}

function handleEdit(name: string) {
  router.push(`/skills/${name}/edit`)
}

function handleDeleteClick(name: string) {
  skillToDelete.value = name
  deleteModalOpen.value = true
}

async function confirmDelete() {
  if (!skillToDelete.value) return

  deleting.value = true
  const success = await deleteSkill(skillToDelete.value)
  deleting.value = false

  if (success) {
    deleteModalOpen.value = false
    skillToDelete.value = null
  }
}
</script>

<template>
  <div>
    <div class="mb-6">
      <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Skills</h1>
      <p class="mt-1 text-sm" style="color: var(--text-muted);">Manage and test your OpenSkills</p>
    </div>

    <!-- Loading state -->
    <div v-if="loading && filteredSkills.length === 0" class="py-12">
      <LoadingSpinner size="lg" />
    </div>

    <!-- Error state -->
    <div v-else-if="error" class="rounded-lg p-4" style="background-color: rgba(239, 68, 68, 0.1); border: 1px solid rgba(239, 68, 68, 0.2);">
      <p class="text-sm" style="color: #ef4444;">{{ error }}</p>
      <button class="mt-2 btn btn-secondary btn-sm" @click="fetchSkills">Retry</button>
    </div>

    <!-- Empty state -->
    <EmptyState
      v-else-if="filteredSkills.length === 0"
      title="No skills found"
      description="Get started by creating your first skill."
    >
      <router-link to="/skills/new" class="btn btn-primary">
        Create Skill
      </router-link>
    </EmptyState>

    <!-- Skills grid -->
    <div v-else class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
      <SkillCard
        v-for="skill in filteredSkills"
        :key="skill.name"
        :skill="skill"
        @view="handleView"
        @edit="handleEdit"
        @delete="handleDeleteClick"
      />
    </div>

    <!-- Delete confirmation modal -->
    <BaseModal
      :open="deleteModalOpen"
      title="Delete Skill"
      @close="deleteModalOpen = false"
    >
      <p class="text-sm" style="color: var(--text-muted);">
        Are you sure you want to delete <strong style="color: var(--text-primary);">{{ skillToDelete }}</strong>?
        This action cannot be undone.
      </p>
      <template #footer>
        <div class="flex justify-end space-x-3">
          <button class="btn btn-secondary" @click="deleteModalOpen = false">Cancel</button>
          <button class="btn btn-danger" :disabled="deleting" @click="confirmDelete">
            <LoadingSpinner v-if="deleting" size="sm" class="mr-2" />
            Delete
          </button>
        </div>
      </template>
    </BaseModal>
  </div>
</template>
