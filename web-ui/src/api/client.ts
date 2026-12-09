// Base API client.
//
// The UI is served by the kungfu server itself (at /ui), so API calls are
// same-origin by default. Set VITE_API_BASE_URL only for a split dev setup;
// `npm run dev` proxies /v1 to localhost:8400 instead.

import { apiKey, requestApiKey } from '../composables/useApiKey'

const API_BASE_URL: string = import.meta.env.VITE_API_BASE_URL || ''

export interface ApiError {
  error: string
  code: string
}

export class ApiClient {
  private baseUrl: string

  constructor(baseUrl: string = API_BASE_URL) {
    this.baseUrl = baseUrl.replace(/\/$/, '')
  }

  private url(path: string, params?: Record<string, string>): string {
    const query = params ? `?${new URLSearchParams(params).toString()}` : ''
    return `${this.baseUrl}${path}${query}`
  }

  private async request<T>(method: string, path: string, body?: unknown, params?: Record<string, string>): Promise<T> {
    // A server started with an API key answers 401 until the user gives us
    // the key; ask once, then retry.
    for (let attempt = 0; attempt < 2; attempt++) {
      const headers: Record<string, string> = {}
      if (body !== undefined) headers['Content-Type'] = 'application/json'
      if (apiKey.value) headers['X-API-Key'] = apiKey.value

      const response = await fetch(this.url(path, params), {
        method,
        headers,
        body: body !== undefined ? JSON.stringify(body) : undefined,
      })

      if (response.status === 401 && attempt === 0) {
        const provided = await requestApiKey(Boolean(apiKey.value))
        if (provided) continue
      }
      if (!response.ok) {
        const error: ApiError = await response
          .json()
          .catch(() => ({ error: response.statusText, code: 'UNKNOWN' }))
        throw new Error(error.error || response.statusText)
      }
      // Some endpoints (file content) answer text/plain
      const type = response.headers.get('content-type') ?? ''
      return (type.includes('application/json') ? response.json() : response.text()) as Promise<T>
    }
    throw new Error('API key required')
  }

  get<T>(path: string, params?: Record<string, string>): Promise<T> {
    return this.request<T>('GET', path, undefined, params)
  }

  post<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>('POST', path, body)
  }

  put<T>(path: string, body?: unknown): Promise<T> {
    return this.request<T>('PUT', path, body)
  }

  delete<T>(path: string): Promise<T> {
    return this.request<T>('DELETE', path)
  }
}

export const apiClient = new ApiClient()
