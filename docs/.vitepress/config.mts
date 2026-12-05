import { defineConfig } from 'vitepress'

const repo = 'https://github.com/yogasw/DockPanda'

export default defineConfig({
  title: 'DockPanda',
  description:
    'A desktop browser launcher with local profiles, embedded web panels and an in-app SDK. The desktop launcher for wick.',
  lang: 'en-US',
  base: '/DockPanda/',
  cleanUrls: true,
  lastUpdated: false,
  srcExclude: ['README.md'],
  head: [
    ['link', { rel: 'icon', type: 'image/svg+xml', href: '/DockPanda/logo.svg' }],
    ['meta', { name: 'theme-color', content: '#12a89d' }]
  ],
  themeConfig: {
    logo: '/logo.svg',
    siteTitle: 'DockPanda',
    nav: [
      { text: 'Guide', link: '/guide/introduction', activeMatch: '/guide/' },
      { text: 'Reference', link: '/reference/api', activeMatch: '/reference/' },
      { text: 'Project', link: '/project/tasks', activeMatch: '/project/' },
      { text: 'Releases', link: `${repo}/releases` }
    ],
    sidebar: {
      '/guide/': [
        {
          text: 'Getting started',
          items: [
            { text: 'Introduction', link: '/guide/introduction' },
            { text: 'Install', link: '/guide/install' },
            { text: 'Updates', link: '/guide/updates' },
            { text: 'Quick start', link: '/guide/quick-start' }
          ]
        },
        {
          text: 'Using DockPanda',
          items: [
            { text: 'Profiles', link: '/guide/profiles' },
            { text: 'Shortcuts & dock', link: '/guide/shortcuts' },
            { text: 'Install a site as an app', link: '/guide/install-a-site-as-an-app' },
            { text: 'Panels & layout', link: '/guide/panels' },
            { text: 'Extensions', link: '/guide/extensions' }
          ]
        },
        {
          text: 'Integrate',
          items: [
            { text: 'Use with wick', link: '/guide/wick' },
            { text: 'Permissions for pages', link: '/guide/connect-a-site' },
            { text: 'Offline', link: '/guide/offline' },
            { text: 'Launch installed apps', link: '/guide/launch-installed-apps' },
            { text: 'Build an in-app browser', link: '/guide/build-a-browser' },
            { text: 'Deep links', link: '/guide/deep-links' },
            { text: 'Android and iOS', link: '/guide/mobile' },
            { text: 'Build your own launcher', link: '/guide/build-your-own' },
            { text: 'Use with AI agents', link: '/guide/ai-agents' }
          ]
        }
      ],
      '/reference/': [
        {
          text: 'Reference',
          items: [
            { text: 'Bridge operations', link: '/reference/api' },
            { text: 'SDK', link: '/reference/sdk' },
            { text: 'Events (SSE)', link: '/reference/events' },
            { text: 'App manifest', link: '/reference/manifest' },
            { text: 'Theme', link: '/reference/theme' },
            { text: 'Capabilities', link: '/reference/capabilities' },
            { text: 'launcher.toml', link: '/reference/launcher-toml' }
          ]
        },
        {
          text: 'Internals',
          items: [{ text: 'Architecture', link: '/architecture' }]
        }
      ],
      '/project/': [
        {
          text: 'Project',
          items: [
            { text: 'Tasks & roadmap', link: '/project/tasks' },
            { text: 'CI measurements', link: '/project/ci-measurements' },
            { text: 'CI cache', link: '/project/ci-cache' },
            { text: 'CI scope', link: '/project/ci-scope' },
            { text: 'Contributing', link: '/project/contributing' },
            { text: 'Changelog', link: '/project/changelog' }
          ]
        }
      ],
      '/architecture': [
        {
          text: 'Internals',
          items: [
            { text: 'Architecture', link: '/architecture' },
            { text: 'Bridge operations', link: '/reference/api' }
          ]
        }
      ]
    },
    socialLinks: [{ icon: 'github', link: repo }],
    search: { provider: 'local' },
    editLink: {
      pattern: `${repo}/edit/develop/docs/:path`,
      text: 'Edit this page on GitHub'
    },
    outline: { level: [2, 3] },
    footer: undefined
  }
})
