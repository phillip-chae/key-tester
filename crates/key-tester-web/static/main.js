import init from './key_tester_web.js'

init().catch((err) => {
  const box = document.getElementById('error')
  box.textContent = 'Key Tester could not start: ' + err
  box.hidden = false
})
