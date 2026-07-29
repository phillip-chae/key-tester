const { app, BrowserWindow, nativeTheme } = require('electron')
const path = require('node:path')

const isDev = !app.isPackaged
const DEV_SERVER_URL = 'http://localhost:5173'

function loadDevServer(win, attempt = 0) {
  win.loadURL(DEV_SERVER_URL).catch(() => {
    if (attempt < 30) {
      setTimeout(() => loadDevServer(win, attempt + 1), 300)
    }
  })
}

function createWindow() {
  const win = new BrowserWindow({
    width: 1280,
    height: 860,
    minWidth: 860,
    minHeight: 600,
    title: 'Key Tester',
    backgroundColor: nativeTheme.shouldUseDarkColors ? '#000000' : '#f5f5f7',
    webPreferences: {
      preload: path.join(__dirname, 'preload.cjs'),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  })

  if (isDev) {
    loadDevServer(win)
    win.webContents.openDevTools({ mode: 'detach' })
  } else {
    win.loadFile(path.join(__dirname, '../dist/index.html'))
  }
}

app.whenReady().then(() => {
  createWindow()

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) createWindow()
  })
})

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') app.quit()
})
