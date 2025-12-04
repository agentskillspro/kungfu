// Base API client configuration

const API_BASE_URL = import.meta.env.VITE_API_BASE_URL || 'http://localhost:8400'

export interface ApiError {
  error: string
  code: string
}

export class ApiClient {
  private baseUrl: string

  constructor(baseUrl: string = API_BASE_URL) {
    this.baseUrl = baseUrl
  }

  async get<T>(path: string, params?: Record<string, string>): Promise<T> {
    const url = new URL(path, this.baseUrl)
    if (params) {
      Object.entries(params).forEach(([key, value]) => {
        url.searchParams.append(key, value)
      })
    }

    const response = await fetch(url.toString())
    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText, code: 'UNKNOWN' }))
      throw new Error(error.error || response.statusText)
    }
    return response.json()
  }

  async post<T>(path: string, body?: unknown): Promise<T> {
    const response = await fetch(`${this.baseUrl}${path}`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: body ? JSON.stringify(body) : undefined,
    })

    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText, code: 'UNKNOWN' }))
      throw new Error(error.error || response.statusText)
    }
    return response.json()
  }

  async put<T>(path: string, body?: unknown): Promise<T> {
    const response = await fetch(`${this.baseUrl}${path}`, {
      method: 'PUT',
      headers: {
        'Content-Type': 'application/json',
      },
      body: body ? JSON.stringify(body) : undefined,
    })

    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText, code: 'UNKNOWN' }))
      throw new Error(error.error || response.statusText)
    }
    return response.json()
  }

  async delete<T>(path: string): Promise<T> {
    const response = await fetch(`${this.baseUrl}${path}`, {
      method: 'DELETE',
    })

    if (!response.ok) {
      const error = await response.json().catch(() => ({ error: response.statusText, code: 'UNKNOWN' }))
      throw new Error(error.error || response.statusText)
    }
    return response.json()
  }
}

export const apiClient = new ApiClient()
