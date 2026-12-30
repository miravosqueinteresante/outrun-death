# JNI: los símbolos nativos se llaman Java_com_outrundeath_game_GameBridge_*,
# así que R8 no debe renombrar ni eliminar la clase GameBridge ni sus métodos.
-keep class com.outrundeath.game.GameBridge { *; }
