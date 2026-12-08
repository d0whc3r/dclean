import { docsLoader } from '@astrojs/starlight/loaders'
import { docsSchema } from '@astrojs/starlight/schema'
import { defineCollection } from 'astro:content'
import { changelogsLoader } from 'starlight-changelogs/loader'

export const collections = {
  docs: defineCollection({ loader: docsLoader(), schema: docsSchema() }),
  changelogs: defineCollection({
    // release-please writes CHANGELOG.md in the conventional-changelog format.
    loader: changelogsLoader([
      { provider: 'conventional-changelog', base: 'changelog', changelog: '../../CHANGELOG.md' },
    ]),
  }),
}
