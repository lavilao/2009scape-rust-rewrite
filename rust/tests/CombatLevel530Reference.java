/* Skills.calculateCombatLevel and CombatLevelTests from pinned upstream 88f3482.
 * Standalone arithmetic reference. No game assets are opened.
 */
public final class CombatLevel530Reference {
    // Attack, Defence, Strength, Hitpoints, Ranged, Prayer, Magic, Summoning.
    static int combat(int[] l, int summoning) {
        int base = l[1] + l[3] + l[5] / 2 + summoning / 2;
        int style = Math.max(l[0] + l[2], Math.max(l[4] * 3 / 2, l[6] * 3 / 2));
        return (base * 10 + style * 13) / 40;
    }
    static void emit(String name, int... levels) {
        System.out.print(name);
        for (int level : levels) System.out.print(" " + level);
        System.out.println(" " + combat(levels, 0) + " " + combat(levels, levels[7]));
    }
    public static void main(String[] args) {
        emit("new-player", 1, 1, 1, 10, 1, 1, 1, 1);
        emit("odd-range", 1, 40, 1, 70, 75, 43, 1, 1);
        emit("odd-magic", 1, 40, 1, 70, 1, 43, 75, 1);
        emit("sum-before-round", 1, 99, 1, 99, 99, 99, 1, 99);
        emit("max-melee", 99, 99, 99, 99, 1, 99, 1, 99);
        emit("max-all", 99, 99, 99, 99, 99, 99, 99, 99);
        for (int i = 1; i <= 99; i++) {
            emit("range-" + i, 1, 40, 1, 70, i, 43, 1, i);
            emit("magic-" + i, 1, 40, 1, 70, 1, 43, i, i);
            emit("melee-" + i, i, i, i, 10, 1, i, 1, i);
        }
    }
}
