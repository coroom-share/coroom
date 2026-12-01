package coroom.android

import android.app.Application
import android.content.Context

class CoroomApp : Application() {
    lateinit var container: AppContainer
        private set

    override fun onCreate() {
        super.onCreate()
        container = AppContainer(this)
        container.start()
    }
}

val Context.container: AppContainer get() = (applicationContext as CoroomApp).container

sealed interface Startup {
    data object Starting : Startup

    data class Ready(val sessionLost: Boolean) : Startup

    data class Failed(val message: String) : Startup
}
