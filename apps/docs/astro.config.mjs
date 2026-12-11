import starlight from '@astrojs/starlight'
import { defineConfig } from 'astro/config'
import starlightChangelogs, { makeChangelogsSidebarLinks } from 'starlight-changelogs'
import starlightImageZoom from 'starlight-image-zoom'
import starlightLinksValidator from 'starlight-links-validator'
import starlightLlmsTxt from 'starlight-llms-txt'
import starlightSidebarTopics from 'starlight-sidebar-topics'

const repo = 'https://github.com/d0whc3r/dclean'
const site = 'https://d0whc3r.github.io/dclean'
// public/og.png is the Overview screenshot cut to 1200x630, the size that link previews show.
const ogImageAlt =
  'The Overview tab of dclean, with the space you can get back by ecosystem and safety level'

// https://starlight.astro.build/reference/configuration/
export default defineConfig({
  site: 'https://d0whc3r.github.io',
  base: '/dclean',
  integrations: [
    starlight({
      title: 'dclean',
      description: 'Find and clean developer caches and build artifacts on macOS and Linux.',
      logo: {
        light: './src/assets/logo-light.svg',
        dark: './src/assets/logo-dark.svg',
      },
      favicon: '/favicon.svg',
      head: [
        { tag: 'link', attrs: { rel: 'icon', href: '/dclean/favicon.ico', sizes: '32x32' } },
        { tag: 'link', attrs: { rel: 'apple-touch-icon', href: '/dclean/apple-touch-icon.png' } },
        { tag: 'link', attrs: { rel: 'manifest', href: '/dclean/manifest.webmanifest' } },
        // The same colour as theme_color of the manifest: the background of the dark theme.
        { tag: 'meta', attrs: { name: 'theme-color', content: '#0d1013' } },
        { tag: 'meta', attrs: { property: 'og:image', content: `${site}/og.png` } },
        { tag: 'meta', attrs: { property: 'og:image:width', content: '1200' } },
        { tag: 'meta', attrs: { property: 'og:image:height', content: '630' } },
        { tag: 'meta', attrs: { property: 'og:image:alt', content: ogImageAlt } },
        { tag: 'meta', attrs: { name: 'twitter:image', content: `${site}/og.png` } },
        { tag: 'meta', attrs: { name: 'twitter:image:alt', content: ogImageAlt } },
      ],
      social: [{ icon: 'github', label: 'GitHub', href: repo }],
      editLink: { baseUrl: `${repo}/edit/main/apps/docs/` },
      customCss: [
        '@fontsource/host-grotesk/latin-400.css',
        '@fontsource/host-grotesk/latin-500.css',
        '@fontsource/atkinson-hyperlegible-mono/latin-400.css',
        './src/styles/theme.css',
      ],
      lastUpdated: true,
      plugins: [
        starlightLinksValidator({
          // docs/api.md renders inside reference/api.mdx, so the validator does not see its headings.
          exclude: ({ file, link }) => file.endsWith('/docs/api.md') && link.startsWith('#'),
        }),
        starlightChangelogs(),
        starlightImageZoom(),
        starlightLlmsTxt(),
        starlightSidebarTopics(
          [
            {
              label: 'User guide',
              link: '/getting-started/install/',
              icon: 'open-book',
              items: [
                {
                  label: 'Getting started',
                  items: [{ autogenerate: { directory: 'getting-started' } }],
                },
                { label: 'Guides', items: [{ autogenerate: { directory: 'guides' } }] },
                { label: 'Concepts', items: [{ autogenerate: { directory: 'concepts' } }] },
                { label: 'Examples', items: [{ autogenerate: { directory: 'examples' } }] },
                {
                  label: 'Troubleshooting',
                  items: [{ autogenerate: { directory: 'troubleshooting' } }],
                },
              ],
            },
            {
              id: 'reference',
              label: 'Reference',
              link: '/reference/cli/',
              icon: 'document',
              items: [
                { autogenerate: { directory: 'reference' } },
                ...makeChangelogsSidebarLinks([
                  { type: 'all', base: 'changelog', label: 'Changelog' },
                ]),
              ],
            },
            {
              label: 'Contributor guide',
              link: '/contributing/setup/',
              icon: 'setting',
              items: [{ autogenerate: { directory: 'contributing' } }],
            },
          ],
          // The changelog pages come from starlight-changelogs, outside the sidebar items.
          { exclude: ['/'], topics: { reference: ['/changelog/**'] } },
        ),
      ],
    }),
  ],
})
