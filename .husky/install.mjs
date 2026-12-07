if (
  process.env.HUSKY === '0' ||
  process.env.CI === 'true' ||
  process.env.NODE_ENV === 'production'
) {
  console.info('Skipping Husky installation in CI, production, or when HUSKY=0.')
} else {
  const { default: husky } = await import('husky')
  const error = husky()
  if (error) {
    throw new Error(error)
  }
}
