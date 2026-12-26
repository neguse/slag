#include <dx/linalg.h>

groupshared uint words_0[256L];

groupshared half halves_0[256L];

ByteAddressBuffer given_0 : register(t0);

RWByteAddressBuffer found_0 : register(u0);

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group_0 : SV_GroupID)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F16, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> small_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F16, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(given_0, 0U, 32U, dx::linalg::MatrixLayout::RowMajor);
    small_0.Store(words_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor);
    small_0.Store(words_0, group_0.x * 64U, group_0.y * 2U, dx::linalg::MatrixLayout::RowMajor);
    small_0.Store(halves_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(given_0, 1024U, 128U, dx::linalg::MatrixLayout::ColMajor).Store(words_0, 128U, 8U, dx::linalg::MatrixLayout::ColMajor);
    GroupMemoryBarrierWithGroupSync();
    dx::linalg::Matrix<dx::linalg::ComponentType::F16, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(words_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor).Store(found_0, 0U, 32U, dx::linalg::MatrixLayout::RowMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F16, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(halves_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor).Store(found_0, 512U, 32U, dx::linalg::MatrixLayout::RowMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(words_0, 128U, 8U, dx::linalg::MatrixLayout::ColMajor).Store(found_0, 2048U, 128U, dx::linalg::MatrixLayout::ColMajor);
}
