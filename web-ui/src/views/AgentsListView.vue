<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useAgents } from '../composables/useAgents'
import LoadingSpinner from '../components/common/LoadingSpinner.vue'
import EmptyState from '../components/common/EmptyState.vue'
import type { AgentInfo } from '../types/agent'

const {
  agents,
  selectedAgent,
  selectedAgentSkills,
  loading,
  error,
  loadAgents,
  addAgent,
  removeAgent,
  loadAgentSkills,
  scanAgent,
} = useAgents()

const showAddModal = ref(false)
const newAgentName = ref('')
const newAgentDir = ref('')
const adding = ref(false)

onMounted(() => {
  loadAgents()
})

const agentTypeLabels: Record<string, string> = {
  universal: 'Universal',
  claude: 'Claude Code',
  kungfu: 'KungFu',
  custom: 'Custom',
}

const agentTypeIcons: Record<string, string> = {
  universal: 'M21 12a9 9 0 01-9 9m9-9a9 9 0 00-9-9m9 9H3m9 9a9 9 0 01-9-9m9 9c1.657 0 3-4.03 3-9s-1.343-9-3-9m0 18c-1.657 0-3-4.03-3-9s1.343-9 3-9m-9 9a9 9 0 019-9',
  claude: 'M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z',
  kungfu: 'M13 10V3L4 14h7v7l9-11h-7z',
  custom: 'M5 3v4M3 5h4M6 17v4m-2-2h4m5-16l2.286 6.857L21 12l-5.714 2.143L13 21l-2.286-6.857L5 12l5.714-2.143L13 3z',
}

async function handleAdd() {
  if (!newAgentName.value || !newAgentDir.value) return
  adding.value = true
  try {
    await addAgent({
      name: newAgentName.value,
      skills_dir: newAgentDir.value,
    })
    showAddModal.value = false
    newAgentName.value = ''
    newAgentDir.value = ''
  } finally {
    adding.value = false
  }
}

async function handleRemove(name: string) {
  if (confirm(`Remove agent directory "${name}"?`)) {
    await removeAgent(name)
  }
}

async function handleSelectAgent(agent: AgentInfo) {
  await loadAgentSkills(agent.name)
}

async function handleScan(name: string) {
  await scanAgent(name)
}
</script>

<template>
  <div>
    <div class="flex justify-between items-center mb-6">
      <div>
        <h1 class="text-2xl font-bold" style="color: var(--text-primary);">Agent Directories</h1>
        <p class="text-sm mt-1" style="color: var(--text-muted);">
          Find skills your agents already use: Claude Code (.claude/skills), .agent/skills, and any directory you add
        </p>
      </div>
      <button class="btn btn-primary" @click="showAddModal = true">
        <svg class="w-4 h-4 mr-2" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
        </svg>
        Add Directory
      </button>
    </div>

    <!-- Error -->
    <div
      v-if="error"
      class="mb-4 rounded-lg p-3 text-sm"
      style="background-color: rgba(239, 68, 68, 0.1); color: #ef4444;"
    >
      {{ error }}
    </div>

    <div v-if="loading && agents.length === 0" class="py-12">
      <LoadingSpinner size="lg" />
    </div>

    <EmptyState
      v-else-if="agents.length === 0"
      title="No agent directories configured"
      description="Add directories to discover skills from Claude Code, Cursor, and other AI tools."
    >
      <button class="btn btn-primary" @click="showAddModal = true">Add Directory</button>
    </EmptyState>

    <div v-else class="grid lg:grid-cols-3 gap-6">
      <!-- Agent List -->
      <div class="lg:col-span-1 space-y-3">
        <div
          v-for="agent in agents"
          :key="agent.name"
          class="card cursor-pointer transition-all hover:shadow-md"
          :class="{ 'ring-2 ring-blue-500': selectedAgent?.name === agent.name }"
          @click="handleSelectAgent(agent)"
        >
          <div class="card-body">
            <div class="flex items-start justify-between">
              <div class="flex items-center gap-3">
                <!-- Agent Type Icon -->
                <div
                  class="w-10 h-10 rounded-lg flex items-center justify-center"
                  :style="{
                    backgroundColor: agent.exists ? 'rgba(59, 130, 246, 0.1)' : 'rgba(239, 68, 68, 0.1)',
                  }"
                >
                  <svg
                    class="w-5 h-5"
                    :style="{ color: agent.exists ? '#3b82f6' : '#ef4444' }"
                    fill="none"
                    stroke="currentColor"
                    viewBox="0 0 24 24"
                  >
                    <path
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      stroke-width="2"
                      :d="agentTypeIcons[agent.agent_type] || agentTypeIcons.custom"
                    />
                  </svg>
                </div>
                <div>
                  <h3 class="font-semibold text-sm" style="color: var(--text-primary);">{{ agent.name }}</h3>
                  <p class="text-xs truncate max-w-[150px]" style="color: var(--text-muted);" :title="agent.skills_dir">
                    {{ agent.skills_dir }}
                  </p>
                </div>
              </div>
              <div class="text-right">
                <span class="badge" :class="agent.exists ? 'badge-green' : 'badge-red'">
                  {{ agent.skill_count }} skills
                </span>
              </div>
            </div>
            <div class="flex items-center gap-2 mt-2">
              <span class="badge badge-blue text-xs">{{ agentTypeLabels[agent.agent_type] }}</span>
              <span class="badge text-xs" :class="agent.scope === 'global' ? 'badge-purple' : 'badge-gray'">
                {{ agent.scope }}
              </span>
            </div>
          </div>
        </div>
      </div>

      <!-- Selected Agent Skills -->
      <div class="lg:col-span-2">
        <div v-if="!selectedAgent" class="card">
          <div class="card-body text-center py-12" style="color: var(--text-muted);">
            <svg class="w-12 h-12 mx-auto mb-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 15l-2 5L9 9l11 4-5 2zm0 0l5 5M7.188 2.239l.777 2.897M5.136 7.965l-2.898-.777M13.95 4.05l-2.122 2.122m-5.657 5.656l-2.12 2.122" />
            </svg>
            <p>Select an agent directory to view discovered skills</p>
          </div>
        </div>

        <div v-else>
          <div class="flex justify-between items-center mb-4">
            <div>
              <h2 class="text-lg font-semibold" style="color: var(--text-primary);">{{ selectedAgent.name }}</h2>
              <p class="text-sm" style="color: var(--text-muted);">{{ selectedAgent.expanded_path || selectedAgent.skills_dir }}</p>
            </div>
            <div class="flex gap-2">
              <button class="btn btn-secondary btn-sm" @click="handleScan(selectedAgent.name)" :disabled="loading">
                <svg class="w-4 h-4 mr-1" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
                </svg>
                Rescan
              </button>
              <button
                v-if="selectedAgent.agent_type === 'custom'"
                class="btn btn-danger btn-sm"
                @click="handleRemove(selectedAgent.name)"
              >
                Remove
              </button>
            </div>
          </div>

          <div v-if="loading" class="py-8">
            <LoadingSpinner />
          </div>

          <div v-else-if="selectedAgentSkills.length === 0" class="card">
            <div class="card-body text-center py-8" style="color: var(--text-muted);">
              <p v-if="!selectedAgent.exists">Directory does not exist</p>
              <p v-else>No skills found in this directory</p>
            </div>
          </div>

          <div v-else class="space-y-2">
            <div
              v-for="skill in selectedAgentSkills"
              :key="skill.name"
              class="card"
            >
              <div class="card-body py-3">
                <div class="flex items-center justify-between">
                  <div>
                    <h4 class="font-medium" style="color: var(--text-primary);">{{ skill.name }}</h4>
                    <p class="text-sm" style="color: var(--text-muted);">{{ skill.description }}</p>
                    <div class="flex items-center gap-2 mt-1">
                      <span v-if="skill.has_scripts" class="badge badge-green text-xs">Scripts</span>
                      <span v-if="skill.has_wasm" class="badge badge-purple text-xs">WASM</span>
                      <span v-if="skill.version" class="text-xs" style="color: var(--text-muted);">v{{ skill.version }}</span>
                    </div>
                  </div>
                  <router-link :to="`/skills/${skill.name}`" class="btn btn-ghost btn-sm">
                    View
                  </router-link>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Add Directory Modal -->
    <Teleport to="body">
      <div
        v-if="showAddModal"
        class="fixed inset-0 z-50 flex items-center justify-center"
        style="background-color: rgba(0, 0, 0, 0.5);"
        @click.self="showAddModal = false"
      >
        <div class="card w-full max-w-md mx-4">
          <div class="card-header flex justify-between items-center">
            <span>Add Agent Directory</span>
            <button class="text-lg" style="color: var(--text-muted);" @click="showAddModal = false">&times;</button>
          </div>
          <div class="card-body space-y-4">
            <div>
              <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Name</label>
              <input
                v-model="newAgentName"
                class="input"
                placeholder="e.g., my-project-skills"
              />
            </div>
            <div>
              <label class="block text-sm font-medium mb-1" style="color: var(--text-secondary);">Directory Path</label>
              <input
                v-model="newAgentDir"
                class="input"
                placeholder="e.g., ~/projects/my-app/.claude/skills"
              />
              <p class="text-xs mt-1" style="color: var(--text-muted);">
                Enter the path to a skills directory (supports ~ for home)
              </p>
            </div>

            <div class="flex justify-end gap-2">
              <button class="btn btn-secondary" @click="showAddModal = false" :disabled="adding">
                Cancel
              </button>
              <button class="btn btn-primary" @click="handleAdd" :disabled="adding || !newAgentName || !newAgentDir">
                <LoadingSpinner v-if="adding" size="sm" class="mr-2" />
                Add Directory
              </button>
            </div>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>
