int by_target()
{
    __target_switch
    {
    case compute: return 1;
    case image_loadstore: return 2;
    default: return 3;
    }
}
int by_stage()
{
    __stage_switch
    {
    case hlsl: return 1;
    case oval: return 2;
    default: return 3;
    }
}
