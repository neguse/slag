target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { [4 x float], [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }

@payload = addrspace(3) global %struct.Payload_0 undef, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.dispatchMesh.struct.Payload_0(i32, i32, i32, i32, %struct.Payload_0 addrspace(3)*) #1

define void @sendsOwn() {
  %1 = alloca [6 x float], align 4
  %2 = alloca [12 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 0
  store float 0.000000e+00, float* %5, align 4
  %6 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 1
  store float 0.000000e+00, float* %6, align 4
  %7 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 2
  store float 0.000000e+00, float* %7, align 4
  %8 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 3
  store float 0.000000e+00, float* %8, align 4
  %9 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 4
  store float 0.000000e+00, float* %9, align 4
  %10 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 5
  store float 0.000000e+00, float* %10, align 4
  %11 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 0
  store float 0.000000e+00, float* %11, align 4
  %12 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 1
  store float 0.000000e+00, float* %12, align 4
  %13 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 2
  store float 0.000000e+00, float* %13, align 4
  %14 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 3
  store float 0.000000e+00, float* %14, align 4
  %15 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 4
  store float 0.000000e+00, float* %15, align 4
  %16 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 5
  store float 0.000000e+00, float* %16, align 4
  %17 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 6
  store float 0.000000e+00, float* %17, align 4
  %18 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 7
  store float 0.000000e+00, float* %18, align 4
  %19 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 8
  store float 0.000000e+00, float* %19, align 4
  %20 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 9
  store float 0.000000e+00, float* %20, align 4
  %21 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 10
  store float 0.000000e+00, float* %21, align 4
  %22 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 11
  store float 0.000000e+00, float* %22, align 4
  %23 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float 0.000000e+00, float* %23, align 4
  %24 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float 0.000000e+00, float* %24, align 4
  %25 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float 0.000000e+00, float* %25, align 4
  %26 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float 0.000000e+00, float* %27, align 4
  %28 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float 0.000000e+00, float* %28, align 4
  %29 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float 0.000000e+00, float* %29, align 4
  %30 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float 0.000000e+00, float* %30, align 4
  %31 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float 0.000000e+00, float* %31, align 4
  %32 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float 0.000000e+00, float* %32, align 4
  %33 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float 0.000000e+00, float* %33, align 4
  %34 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float 0.000000e+00, float* %34, align 4
  store float 2.100000e+01, float* %5, align 4
  store float 2.200000e+01, float* %6, align 4
  store float 2.300000e+01, float* %7, align 4
  store float 2.400000e+01, float* %8, align 4
  store float 2.500000e+01, float* %9, align 4
  store float 2.600000e+01, float* %10, align 4
  %35 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %36 = extractvalue %dx.types.CBufRet.i32 %35, 0
  %37 = extractvalue %dx.types.CBufRet.i32 %35, 1
  %38 = mul i32 %36, 3
  %39 = add i32 %38, 1
  %40 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 %39
  store float 3.000000e+00, float* %40, align 4
  %41 = mul i32 %36, 6
  %42 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %41
  store float 1.000000e+00, float* %42, align 4
  %43 = add i32 %41, 1
  %44 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %43
  store float 2.000000e+00, float* %44, align 4
  %45 = add i32 %41, 2
  %46 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %45
  store float 3.000000e+00, float* %46, align 4
  %47 = add i32 %41, 3
  %48 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %47
  store float 4.000000e+00, float* %48, align 4
  %49 = add i32 %41, 4
  %50 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %49
  store float 5.000000e+00, float* %50, align 4
  %51 = add i32 %41, 5
  %52 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %51
  store float 6.000000e+00, float* %52, align 4
  %53 = load float, float* %11, align 4
  %54 = load float, float* %12, align 4
  %55 = load float, float* %13, align 4
  %56 = load float, float* %14, align 4
  %57 = load float, float* %15, align 4
  %58 = load float, float* %16, align 4
  %59 = load float, float* %17, align 4
  %60 = load float, float* %18, align 4
  %61 = load float, float* %19, align 4
  %62 = load float, float* %20, align 4
  %63 = load float, float* %21, align 4
  %64 = load float, float* %22, align 4
  store float %53, float* %23, align 4
  store float %54, float* %24, align 4
  store float %55, float* %25, align 4
  store float %56, float* %26, align 4
  store float %57, float* %27, align 4
  store float %58, float* %28, align 4
  store float %59, float* %29, align 4
  store float %60, float* %30, align 4
  store float %61, float* %31, align 4
  store float %62, float* %32, align 4
  store float %63, float* %33, align 4
  store float %64, float* %34, align 4
  %65 = mul i32 %37, 6
  %66 = add i32 %65, %36
  %67 = add i32 %66, 3
  %68 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %67
  store float 4.000000e+01, float* %68, align 4
  %69 = load float, float* %23, align 4
  %70 = load float, float* %24, align 4
  %71 = load float, float* %25, align 4
  %72 = load float, float* %26, align 4
  %73 = load float, float* %27, align 4
  %74 = load float, float* %28, align 4
  %75 = load float, float* %29, align 4
  %76 = load float, float* %30, align 4
  %77 = load float, float* %31, align 4
  %78 = load float, float* %32, align 4
  %79 = load float, float* %33, align 4
  %80 = load float, float* %34, align 4
  %81 = load float, float* %5, align 4
  %82 = load float, float* %6, align 4
  %83 = load float, float* %7, align 4
  %84 = load float, float* %8, align 4
  %85 = load float, float* %9, align 4
  %86 = load float, float* %10, align 4
  %87 = load float, float* %5, align 4
  %88 = load float, float* %6, align 4
  %89 = load float, float* %7, align 4
  %90 = load float, float* %8, align 4
  %91 = load float, float* %9, align 4
  %92 = load float, float* %10, align 4
  %93 = load float, float* %11, align 4
  %94 = load float, float* %12, align 4
  %95 = load float, float* %13, align 4
  %96 = load float, float* %14, align 4
  %97 = load float, float* %15, align 4
  %98 = load float, float* %16, align 4
  %99 = load float, float* %17, align 4
  %100 = load float, float* %18, align 4
  %101 = load float, float* %19, align 4
  %102 = load float, float* %20, align 4
  %103 = load float, float* %21, align 4
  %104 = load float, float* %22, align 4
  %105 = load float, float* %23, align 4
  %106 = load float, float* %24, align 4
  %107 = load float, float* %25, align 4
  %108 = load float, float* %26, align 4
  %109 = load float, float* %27, align 4
  %110 = load float, float* %28, align 4
  %111 = load float, float* %29, align 4
  %112 = load float, float* %30, align 4
  %113 = load float, float* %31, align 4
  %114 = load float, float* %32, align 4
  %115 = load float, float* %33, align 4
  %116 = load float, float* %34, align 4
  %117 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 0, i32 0
  store float 0.000000e+00, float addrspace(3)* %117, align 4
  %118 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 0, i32 1
  store float 0.000000e+00, float addrspace(3)* %118, align 4
  %119 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 0, i32 2
  store float 0.000000e+00, float addrspace(3)* %119, align 4
  %120 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 0, i32 3
  store float 0.000000e+00, float addrspace(3)* %120, align 4
  %121 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 0
  store float %87, float addrspace(3)* %121, align 4
  %122 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 1
  store float %88, float addrspace(3)* %122, align 4
  %123 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 2
  store float %89, float addrspace(3)* %123, align 4
  %124 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 3
  store float %90, float addrspace(3)* %124, align 4
  %125 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 4
  store float %91, float addrspace(3)* %125, align 4
  %126 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 1, i32 5
  store float %92, float addrspace(3)* %126, align 4
  %127 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 0
  store float %93, float addrspace(3)* %127, align 4
  %128 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 1
  store float %94, float addrspace(3)* %128, align 4
  %129 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 2
  store float %95, float addrspace(3)* %129, align 4
  %130 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 3
  store float %96, float addrspace(3)* %130, align 4
  %131 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 4
  store float %97, float addrspace(3)* %131, align 4
  %132 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 0, i32 5
  store float %98, float addrspace(3)* %132, align 4
  %133 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 0
  store float %99, float addrspace(3)* %133, align 4
  %134 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 1
  store float %100, float addrspace(3)* %134, align 4
  %135 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 2
  store float %101, float addrspace(3)* %135, align 4
  %136 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 3
  store float %102, float addrspace(3)* %136, align 4
  %137 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 4
  store float %103, float addrspace(3)* %137, align 4
  %138 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 2, i32 1, i32 5
  store float %104, float addrspace(3)* %138, align 4
  %139 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 0
  store float %105, float addrspace(3)* %139, align 4
  %140 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 2
  store float %106, float addrspace(3)* %140, align 4
  %141 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 4
  store float %107, float addrspace(3)* %141, align 4
  %142 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 1
  store float %108, float addrspace(3)* %142, align 4
  %143 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 3
  store float %109, float addrspace(3)* %143, align 4
  %144 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 0, i32 5
  store float %110, float addrspace(3)* %144, align 4
  %145 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 0
  store float %111, float addrspace(3)* %145, align 4
  %146 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 2
  store float %112, float addrspace(3)* %146, align 4
  %147 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 4
  store float %113, float addrspace(3)* %147, align 4
  %148 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 1
  store float %114, float addrspace(3)* %148, align 4
  %149 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 3
  store float %115, float addrspace(3)* %149, align 4
  %150 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 3, i32 1, i32 5
  store float %116, float addrspace(3)* %150, align 4
  %151 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 0
  store float %69, float addrspace(3)* %151, align 4
  %152 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 1
  store float %70, float addrspace(3)* %152, align 4
  %153 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 2
  store float %71, float addrspace(3)* %153, align 4
  %154 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 3
  store float %72, float addrspace(3)* %154, align 4
  %155 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 4
  store float %73, float addrspace(3)* %155, align 4
  %156 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 0, i32 5
  store float %74, float addrspace(3)* %156, align 4
  %157 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 0
  store float %75, float addrspace(3)* %157, align 4
  %158 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 1
  store float %76, float addrspace(3)* %158, align 4
  %159 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 2
  store float %77, float addrspace(3)* %159, align 4
  %160 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 3
  store float %78, float addrspace(3)* %160, align 4
  %161 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 4
  store float %79, float addrspace(3)* %161, align 4
  %162 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 0, i32 1, i32 5
  store float %80, float addrspace(3)* %162, align 4
  %163 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 0
  store float %81, float addrspace(3)* %163, align 4
  %164 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 2
  store float %82, float addrspace(3)* %164, align 4
  %165 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 4
  store float %83, float addrspace(3)* %165, align 4
  %166 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 1
  store float %84, float addrspace(3)* %166, align 4
  %167 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 3
  store float %85, float addrspace(3)* %167, align 4
  %168 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 1, i32 5
  store float %86, float addrspace(3)* %168, align 4
  %169 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @payload, i32 0, i32 4, i32 2
  store float 9.000000e+00, float addrspace(3)* %169, align 4
  call void @dx.op.dispatchMesh.struct.Payload_0(i32 173, i32 1, i32 2, i32 1, %struct.Payload_0 addrspace(3)* @payload)  ; DispatchMesh(threadGroupCountX,threadGroupCountY,threadGroupCountZ,payload)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"as", i32 6, i32 5}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{void ()* @sendsOwn, !"sendsOwn", null, !4, !8}
!8 = !{i32 10, !9}
!9 = !{!10, i32 212}
!10 = !{i32 1, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { [4 x float], [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }

@shared_ = addrspace(3) global %struct.Payload_0 undef, align 4

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.dispatchMesh.struct.Payload_0(i32, i32, i32, i32, %struct.Payload_0 addrspace(3)*) #1

define void @sendsShared() {
  %1 = alloca [6 x float], align 4
  %2 = alloca [12 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 0
  store float 0.000000e+00, float* %5, align 4
  %6 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 1
  store float 0.000000e+00, float* %6, align 4
  %7 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 2
  store float 0.000000e+00, float* %7, align 4
  %8 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 3
  store float 0.000000e+00, float* %8, align 4
  %9 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 4
  store float 0.000000e+00, float* %9, align 4
  %10 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 5
  store float 0.000000e+00, float* %10, align 4
  %11 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 0
  store float 0.000000e+00, float* %11, align 4
  %12 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 1
  store float 0.000000e+00, float* %12, align 4
  %13 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 2
  store float 0.000000e+00, float* %13, align 4
  %14 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 3
  store float 0.000000e+00, float* %14, align 4
  %15 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 4
  store float 0.000000e+00, float* %15, align 4
  %16 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 5
  store float 0.000000e+00, float* %16, align 4
  %17 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 6
  store float 0.000000e+00, float* %17, align 4
  %18 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 7
  store float 0.000000e+00, float* %18, align 4
  %19 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 8
  store float 0.000000e+00, float* %19, align 4
  %20 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 9
  store float 0.000000e+00, float* %20, align 4
  %21 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 10
  store float 0.000000e+00, float* %21, align 4
  %22 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 11
  store float 0.000000e+00, float* %22, align 4
  %23 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float 0.000000e+00, float* %23, align 4
  %24 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float 0.000000e+00, float* %24, align 4
  %25 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float 0.000000e+00, float* %25, align 4
  %26 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float 0.000000e+00, float* %27, align 4
  %28 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float 0.000000e+00, float* %28, align 4
  %29 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float 0.000000e+00, float* %29, align 4
  %30 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float 0.000000e+00, float* %30, align 4
  %31 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float 0.000000e+00, float* %31, align 4
  %32 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float 0.000000e+00, float* %32, align 4
  %33 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float 0.000000e+00, float* %33, align 4
  %34 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float 0.000000e+00, float* %34, align 4
  store float 2.100000e+01, float* %5, align 4
  store float 2.200000e+01, float* %6, align 4
  store float 2.300000e+01, float* %7, align 4
  store float 2.400000e+01, float* %8, align 4
  store float 2.500000e+01, float* %9, align 4
  store float 2.600000e+01, float* %10, align 4
  %35 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %4, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %36 = extractvalue %dx.types.CBufRet.i32 %35, 0
  %37 = extractvalue %dx.types.CBufRet.i32 %35, 1
  %38 = mul i32 %36, 3
  %39 = add i32 %38, 1
  %40 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 %39
  store float 3.000000e+00, float* %40, align 4
  %41 = mul i32 %36, 6
  %42 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %41
  store float 1.000000e+00, float* %42, align 4
  %43 = add i32 %41, 1
  %44 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %43
  store float 2.000000e+00, float* %44, align 4
  %45 = add i32 %41, 2
  %46 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %45
  store float 3.000000e+00, float* %46, align 4
  %47 = add i32 %41, 3
  %48 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %47
  store float 4.000000e+00, float* %48, align 4
  %49 = add i32 %41, 4
  %50 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %49
  store float 5.000000e+00, float* %50, align 4
  %51 = add i32 %41, 5
  %52 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %51
  store float 6.000000e+00, float* %52, align 4
  %53 = load float, float* %11, align 4
  %54 = load float, float* %12, align 4
  %55 = load float, float* %13, align 4
  %56 = load float, float* %14, align 4
  %57 = load float, float* %15, align 4
  %58 = load float, float* %16, align 4
  %59 = load float, float* %17, align 4
  %60 = load float, float* %18, align 4
  %61 = load float, float* %19, align 4
  %62 = load float, float* %20, align 4
  %63 = load float, float* %21, align 4
  %64 = load float, float* %22, align 4
  store float %53, float* %23, align 4
  store float %54, float* %24, align 4
  store float %55, float* %25, align 4
  store float %56, float* %26, align 4
  store float %57, float* %27, align 4
  store float %58, float* %28, align 4
  store float %59, float* %29, align 4
  store float %60, float* %30, align 4
  store float %61, float* %31, align 4
  store float %62, float* %32, align 4
  store float %63, float* %33, align 4
  store float %64, float* %34, align 4
  %65 = mul i32 %37, 6
  %66 = add i32 %65, %36
  %67 = add i32 %66, 3
  %68 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %67
  store float 4.000000e+01, float* %68, align 4
  %69 = load float, float* %23, align 4
  %70 = load float, float* %24, align 4
  %71 = load float, float* %25, align 4
  %72 = load float, float* %26, align 4
  %73 = load float, float* %27, align 4
  %74 = load float, float* %28, align 4
  %75 = load float, float* %29, align 4
  %76 = load float, float* %30, align 4
  %77 = load float, float* %31, align 4
  %78 = load float, float* %32, align 4
  %79 = load float, float* %33, align 4
  %80 = load float, float* %34, align 4
  %81 = load float, float* %5, align 4
  %82 = load float, float* %6, align 4
  %83 = load float, float* %7, align 4
  %84 = load float, float* %8, align 4
  %85 = load float, float* %9, align 4
  %86 = load float, float* %10, align 4
  %87 = load float, float* %5, align 4
  %88 = load float, float* %6, align 4
  %89 = load float, float* %7, align 4
  %90 = load float, float* %8, align 4
  %91 = load float, float* %9, align 4
  %92 = load float, float* %10, align 4
  %93 = load float, float* %11, align 4
  %94 = load float, float* %12, align 4
  %95 = load float, float* %13, align 4
  %96 = load float, float* %14, align 4
  %97 = load float, float* %15, align 4
  %98 = load float, float* %16, align 4
  %99 = load float, float* %17, align 4
  %100 = load float, float* %18, align 4
  %101 = load float, float* %19, align 4
  %102 = load float, float* %20, align 4
  %103 = load float, float* %21, align 4
  %104 = load float, float* %22, align 4
  %105 = load float, float* %23, align 4
  %106 = load float, float* %24, align 4
  %107 = load float, float* %25, align 4
  %108 = load float, float* %26, align 4
  %109 = load float, float* %27, align 4
  %110 = load float, float* %28, align 4
  %111 = load float, float* %29, align 4
  %112 = load float, float* %30, align 4
  %113 = load float, float* %31, align 4
  %114 = load float, float* %32, align 4
  %115 = load float, float* %33, align 4
  %116 = load float, float* %34, align 4
  %117 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 0, i32 0
  store float 0.000000e+00, float addrspace(3)* %117, align 4
  %118 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 0, i32 1
  store float 0.000000e+00, float addrspace(3)* %118, align 4
  %119 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 0, i32 2
  store float 0.000000e+00, float addrspace(3)* %119, align 4
  %120 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 0, i32 3
  store float 0.000000e+00, float addrspace(3)* %120, align 4
  %121 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 0
  store float %87, float addrspace(3)* %121, align 4
  %122 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 1
  store float %88, float addrspace(3)* %122, align 4
  %123 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 2
  store float %89, float addrspace(3)* %123, align 4
  %124 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 3
  store float %90, float addrspace(3)* %124, align 4
  %125 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 4
  store float %91, float addrspace(3)* %125, align 4
  %126 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 5
  store float %92, float addrspace(3)* %126, align 4
  %127 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 0
  store float %93, float addrspace(3)* %127, align 4
  %128 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 1
  store float %94, float addrspace(3)* %128, align 4
  %129 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 2
  store float %95, float addrspace(3)* %129, align 4
  %130 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 3
  store float %96, float addrspace(3)* %130, align 4
  %131 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 4
  store float %97, float addrspace(3)* %131, align 4
  %132 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 0, i32 5
  store float %98, float addrspace(3)* %132, align 4
  %133 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 0
  store float %99, float addrspace(3)* %133, align 4
  %134 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 1
  store float %100, float addrspace(3)* %134, align 4
  %135 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 2
  store float %101, float addrspace(3)* %135, align 4
  %136 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 3
  store float %102, float addrspace(3)* %136, align 4
  %137 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 4
  store float %103, float addrspace(3)* %137, align 4
  %138 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 1, i32 5
  store float %104, float addrspace(3)* %138, align 4
  %139 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 0
  store float %105, float addrspace(3)* %139, align 4
  %140 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 2
  store float %106, float addrspace(3)* %140, align 4
  %141 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 4
  store float %107, float addrspace(3)* %141, align 4
  %142 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 1
  store float %108, float addrspace(3)* %142, align 4
  %143 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 3
  store float %109, float addrspace(3)* %143, align 4
  %144 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 0, i32 5
  store float %110, float addrspace(3)* %144, align 4
  %145 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 0
  store float %111, float addrspace(3)* %145, align 4
  %146 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 2
  store float %112, float addrspace(3)* %146, align 4
  %147 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 4
  store float %113, float addrspace(3)* %147, align 4
  %148 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 1
  store float %114, float addrspace(3)* %148, align 4
  %149 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 3
  store float %115, float addrspace(3)* %149, align 4
  %150 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 3, i32 1, i32 5
  store float %116, float addrspace(3)* %150, align 4
  %151 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 0
  store float %69, float addrspace(3)* %151, align 4
  %152 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 1
  store float %70, float addrspace(3)* %152, align 4
  %153 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 2
  store float %71, float addrspace(3)* %153, align 4
  %154 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 3
  store float %72, float addrspace(3)* %154, align 4
  %155 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 4
  store float %73, float addrspace(3)* %155, align 4
  %156 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 0, i32 5
  store float %74, float addrspace(3)* %156, align 4
  %157 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 0
  store float %75, float addrspace(3)* %157, align 4
  %158 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 1
  store float %76, float addrspace(3)* %158, align 4
  %159 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 2
  store float %77, float addrspace(3)* %159, align 4
  %160 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 3
  store float %78, float addrspace(3)* %160, align 4
  %161 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 4
  store float %79, float addrspace(3)* %161, align 4
  %162 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 1, i32 5
  store float %80, float addrspace(3)* %162, align 4
  %163 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 0
  store float %81, float addrspace(3)* %163, align 4
  %164 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 2
  store float %82, float addrspace(3)* %164, align 4
  %165 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 4
  store float %83, float addrspace(3)* %165, align 4
  %166 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 1
  store float %84, float addrspace(3)* %166, align 4
  %167 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 3
  store float %85, float addrspace(3)* %167, align 4
  %168 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 1, i32 5
  store float %86, float addrspace(3)* %168, align 4
  %169 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 2
  store float 9.000000e+00, float addrspace(3)* %169, align 4
  %170 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 1, i32 %39
  %171 = load float, float addrspace(3)* %170, align 4
  %172 = fadd fast float %171, 3.000000e+00
  store float %172, float addrspace(3)* %170, align 4
  %173 = mul i32 %37, 3
  %174 = add i32 %173, 1
  %175 = add i32 %173, 2
  %176 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 %36, i32 %173
  store float 7.000000e+00, float addrspace(3)* %176, align 4
  %177 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 %36, i32 %174
  store float 8.000000e+00, float addrspace(3)* %177, align 4
  %178 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 2, i32 %36, i32 %175
  store float 9.000000e+00, float addrspace(3)* %178, align 4
  %179 = add i32 3, %36
  %180 = getelementptr %struct.Payload_0, %struct.Payload_0 addrspace(3)* @shared_, i32 0, i32 4, i32 0, i32 %37, i32 %179
  store float 4.000000e+00, float addrspace(3)* %180, align 4
  call void @dx.op.dispatchMesh.struct.Payload_0(i32 173, i32 1, i32 1, i32 3, %struct.Payload_0 addrspace(3)* @shared_)  ; DispatchMesh(threadGroupCountX,threadGroupCountY,threadGroupCountZ,payload)
  ret void
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!7}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"as", i32 6, i32 5}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{void ()* @sendsShared, !"sendsShared", null, !4, !8}
!8 = !{i32 10, !9}
!9 = !{!10, i32 212}
!10 = !{i32 1, i32 1, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%struct.Part_0 = type { [2 x [6 x float]], [6 x float], float }
%struct.Payload_0 = type { [4 x float], [6 x float], [2 x [6 x float]], [2 x [6 x float]], %struct.Part_0 }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readonly
declare %struct.Payload_0* @dx.op.getMeshPayload.struct.Payload_0(i32) #0

; Function Attrs: nounwind
declare void @dx.op.setMeshOutputCounts(i32, i32, i32) #1

; Function Attrs: nounwind
declare void @dx.op.emitIndices(i32, i32, i32, i32, i32) #1

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #0

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #0

; Function Attrs: nounwind
declare void @dx.op.storeVertexOutput.f32(i32, i32, i32, i8, float, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storePrimitiveOutput.f32(i32, i32, i32, i8, float, i32) #1

define void @draws() {
  %1 = alloca [12 x float], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %struct.Payload_0* @dx.op.getMeshPayload.struct.Payload_0(i32 170)  ; GetMeshPayload()
  call void @dx.op.setMeshOutputCounts(i32 168, i32 3, i32 2)  ; SetMeshOutputCounts(numVertices,numPrimitives)
  call void @dx.op.emitIndices(i32 169, i32 0, i32 0, i32 1, i32 2)  ; EmitIndices(PrimitiveIndex,VertexIndex0,VertexIndex1,VertexIndex2)
  call void @dx.op.emitIndices(i32 169, i32 1, i32 2, i32 1, i32 0)  ; EmitIndices(PrimitiveIndex,VertexIndex0,VertexIndex1,VertexIndex2)
  br label %4

; <label>:4                                       ; preds = %122, %0
  %5 = phi i32 [ 0, %0 ], [ %243, %122 ]
  %6 = icmp ult i32 %5, 2
  br i1 %6, label %122, label %7

; <label>:7                                       ; preds = %4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 0, float 1.000000e+00, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 1, float 1.000000e+00, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 2, float 1.000000e+00, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 3, float 1.000000e+00, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %8 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 0
  %9 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 2
  %10 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 4
  %11 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 1
  %12 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 3
  %13 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 5
  %14 = load float, float* %8, align 4
  %15 = load float, float* %9, align 4
  %16 = load float, float* %10, align 4
  %17 = load float, float* %11, align 4
  %18 = load float, float* %12, align 4
  %19 = load float, float* %13, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 0, float %14, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 1, float %15, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 2, float %16, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 0, float %17, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 1, float %18, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 2, float %19, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %20 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 0
  %21 = load float, float* %20, align 4
  %22 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 1
  %23 = load float, float* %22, align 4
  %24 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 2
  %25 = load float, float* %24, align 4
  %26 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 3
  %27 = load float, float* %26, align 4
  %28 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 4
  %29 = load float, float* %28, align 4
  %30 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 0, i32 5
  %31 = load float, float* %30, align 4
  %32 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 0
  %33 = load float, float* %32, align 4
  %34 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 1
  %35 = load float, float* %34, align 4
  %36 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 2
  %37 = load float, float* %36, align 4
  %38 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 3
  %39 = load float, float* %38, align 4
  %40 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 4
  %41 = load float, float* %40, align 4
  %42 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 1, i32 5
  %43 = load float, float* %42, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 0, float %21, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 1, float %23, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 2, float %25, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 0, float %27, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 1, float %29, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 2, float %31, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 0, float %33, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 1, float %35, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 2, float %37, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 0, float %39, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 1, float %41, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 2, float %43, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %44 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %45 = extractvalue %dx.types.CBufRet.i32 %44, 0
  %46 = extractvalue %dx.types.CBufRet.i32 %44, 1
  %47 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 0
  %48 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 2
  %49 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 4
  %50 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 1
  %51 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 3
  %52 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 5
  %53 = load float, float* %47, align 4
  %54 = load float, float* %48, align 4
  %55 = load float, float* %49, align 4
  %56 = load float, float* %50, align 4
  %57 = load float, float* %51, align 4
  %58 = load float, float* %52, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 0, float %53, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 1, float %54, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 2, float %55, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 0, float %56, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 1, float %57, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 2, float %58, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %59 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 0
  %60 = load float, float* %59, align 4
  %61 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 1
  %62 = load float, float* %61, align 4
  %63 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 2
  %64 = load float, float* %63, align 4
  %65 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 3
  %66 = load float, float* %65, align 4
  %67 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 4
  %68 = load float, float* %67, align 4
  %69 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 5
  %70 = load float, float* %69, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 0, float %60, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 1, float %62, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 2, float %64, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 0, float %66, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 1, float %68, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 2, float %70, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %71 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 0
  %72 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 1
  %73 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 2
  %74 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 3
  %75 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 4
  %76 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 %46, i32 5
  %77 = load float, float* %71, align 4
  %78 = load float, float* %72, align 4
  %79 = load float, float* %73, align 4
  %80 = load float, float* %74, align 4
  %81 = load float, float* %75, align 4
  %82 = load float, float* %76, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 0, i8 0, float %77, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 1, i8 0, float %78, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 2, i8 0, float %79, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 0, i8 1, float %80, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 1, i8 1, float %81, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 2, i8 1, float %82, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %83 = add i32 4, %46
  %84 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 %45, i32 %83
  %85 = load float, float* %84, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 5, i32 0, i8 0, float %85, i32 2)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %86 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 0
  %87 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 1
  %88 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 2
  %89 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 3
  %90 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 4
  %91 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 5
  %92 = load float, float* %86, align 4
  %93 = load float, float* %87, align 4
  %94 = load float, float* %88, align 4
  %95 = load float, float* %89, align 4
  %96 = load float, float* %90, align 4
  %97 = load float, float* %91, align 4
  %98 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 0
  %99 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 1
  %100 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 2
  %101 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 3
  %102 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 4
  %103 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 5
  %104 = load float, float* %98, align 4
  %105 = load float, float* %99, align 4
  %106 = load float, float* %100, align 4
  %107 = load float, float* %101, align 4
  %108 = load float, float* %102, align 4
  %109 = load float, float* %103, align 4
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 0, i8 0, float %92, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 1, i8 0, float %93, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 2, i8 0, float %94, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 0, i8 1, float %95, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 1, i8 1, float %96, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 2, i8 1, float %97, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 3, i8 0, float %104, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 4, i8 0, float %105, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 5, i8 0, float %106, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 3, i8 1, float %107, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 4, i8 1, float %108, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 5, i8 1, float %109, i32 0)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  %110 = load float, float* %20, align 4
  %111 = load float, float* %22, align 4
  %112 = load float, float* %24, align 4
  %113 = load float, float* %26, align 4
  %114 = load float, float* %28, align 4
  %115 = load float, float* %30, align 4
  %116 = load float, float* %32, align 4
  %117 = load float, float* %34, align 4
  %118 = load float, float* %36, align 4
  %119 = load float, float* %38, align 4
  %120 = load float, float* %40, align 4
  %121 = load float, float* %42, align 4
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 0, i8 0, float %110, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 1, i8 0, float %111, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 2, i8 0, float %112, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 0, i8 1, float %113, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 1, i8 1, float %114, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 2, i8 1, float %115, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 3, i8 0, float %116, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 4, i8 0, float %117, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 5, i8 0, float %118, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 3, i8 1, float %119, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 4, i8 1, float %120, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  call void @dx.op.storePrimitiveOutput.f32(i32 172, i32 0, i32 5, i8 1, float %121, i32 1)  ; StorePrimitiveOutput(outputSigId,rowIndex,colIndex,value,primitiveIndex)
  ret void

; <label>:122                                     ; preds = %4
  %123 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 0
  store float 0.000000e+00, float* %123, align 4
  %124 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 1
  store float 0.000000e+00, float* %124, align 4
  %125 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 2
  store float 0.000000e+00, float* %125, align 4
  %126 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 3
  store float 0.000000e+00, float* %126, align 4
  %127 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 4
  store float 0.000000e+00, float* %127, align 4
  %128 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 5
  store float 0.000000e+00, float* %128, align 4
  %129 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 6
  store float 0.000000e+00, float* %129, align 4
  %130 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 7
  store float 0.000000e+00, float* %130, align 4
  %131 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 8
  store float 0.000000e+00, float* %131, align 4
  %132 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 9
  store float 0.000000e+00, float* %132, align 4
  %133 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 10
  store float 0.000000e+00, float* %133, align 4
  %134 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 11
  store float 0.000000e+00, float* %134, align 4
  %135 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 0
  %136 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 2
  %137 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 4
  %138 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 1
  %139 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 3
  %140 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 0, i32 5
  %141 = load float, float* %135, align 4
  %142 = load float, float* %136, align 4
  %143 = load float, float* %137, align 4
  %144 = load float, float* %138, align 4
  %145 = load float, float* %139, align 4
  %146 = load float, float* %140, align 4
  %147 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 0
  %148 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 2
  %149 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 4
  %150 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 1
  %151 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 3
  %152 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 3, i32 1, i32 5
  %153 = load float, float* %147, align 4
  %154 = load float, float* %148, align 4
  %155 = load float, float* %149, align 4
  %156 = load float, float* %150, align 4
  %157 = load float, float* %151, align 4
  %158 = load float, float* %152, align 4
  %159 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 0
  %160 = load float, float* %159, align 4
  %161 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 1
  %162 = load float, float* %161, align 4
  %163 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 2
  %164 = load float, float* %163, align 4
  %165 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 3
  %166 = load float, float* %165, align 4
  %167 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 4
  %168 = load float, float* %167, align 4
  %169 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 0, i32 5
  %170 = load float, float* %169, align 4
  %171 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 0
  %172 = load float, float* %171, align 4
  %173 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 1
  %174 = load float, float* %173, align 4
  %175 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 2
  %176 = load float, float* %175, align 4
  %177 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 3
  %178 = load float, float* %177, align 4
  %179 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 4
  %180 = load float, float* %179, align 4
  %181 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 0, i32 1, i32 5
  %182 = load float, float* %181, align 4
  store float %160, float* %123, align 4
  store float %162, float* %124, align 4
  store float %164, float* %125, align 4
  store float %166, float* %126, align 4
  store float %168, float* %127, align 4
  store float %170, float* %128, align 4
  store float %172, float* %129, align 4
  store float %174, float* %130, align 4
  store float %176, float* %131, align 4
  store float %178, float* %132, align 4
  store float %180, float* %133, align 4
  store float %182, float* %134, align 4
  %183 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %184 = extractvalue %dx.types.CBufRet.i32 %183, 0
  %185 = extractvalue %dx.types.CBufRet.i32 %183, 1
  %186 = mul i32 %184, 3
  %187 = add i32 %186, 2
  %188 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 2, i32 %185, i32 %187
  %189 = load float, float* %188, align 4
  %190 = uitofp i32 %5 to float
  %191 = fadd fast float %189, %190
  %192 = mul i32 %184, 2
  %193 = add i32 %192, %185
  %194 = mul i32 %193, 3
  %195 = add i32 %194, 1
  %196 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 %195
  store float %191, float* %196, align 4
  %197 = load float, float* %123, align 4
  %198 = load float, float* %124, align 4
  %199 = load float, float* %125, align 4
  %200 = load float, float* %126, align 4
  %201 = load float, float* %127, align 4
  %202 = load float, float* %128, align 4
  %203 = load float, float* %129, align 4
  %204 = load float, float* %130, align 4
  %205 = load float, float* %131, align 4
  %206 = load float, float* %132, align 4
  %207 = load float, float* %133, align 4
  %208 = load float, float* %134, align 4
  %209 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 0
  %210 = load float, float* %209, align 4
  %211 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 1
  %212 = load float, float* %211, align 4
  %213 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 2
  %214 = load float, float* %213, align 4
  %215 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 0, i32 3
  %216 = load float, float* %215, align 4
  %217 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 0
  %218 = load float, float* %217, align 4
  %219 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 1
  %220 = load float, float* %219, align 4
  %221 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 2
  %222 = load float, float* %221, align 4
  %223 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 3
  %224 = load float, float* %223, align 4
  %225 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 4
  %226 = load float, float* %225, align 4
  %227 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 1, i32 5
  %228 = load float, float* %227, align 4
  %229 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 0
  %230 = load float, float* %229, align 4
  %231 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 2
  %232 = load float, float* %231, align 4
  %233 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 4
  %234 = load float, float* %233, align 4
  %235 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 1
  %236 = load float, float* %235, align 4
  %237 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 3
  %238 = load float, float* %237, align 4
  %239 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 1, i32 5
  %240 = load float, float* %239, align 4
  %241 = getelementptr %struct.Payload_0, %struct.Payload_0* %3, i32 0, i32 4, i32 2
  %242 = load float, float* %241, align 4
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 0, float %210, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 1, float %212, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 2, float %214, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 0, i32 0, i8 3, float %216, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 0, float %218, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 1, float %220, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 0, i8 2, float %222, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 0, float %224, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 1, float %226, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 1, i32 1, i8 2, float %228, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 0, float %141, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 1, float %142, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 0, i8 2, float %143, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 0, float %144, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 1, float %145, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 1, i8 2, float %146, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 0, float %153, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 1, float %154, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 2, i8 2, float %155, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 0, float %156, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 1, float %157, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 2, i32 3, i8 2, float %158, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 0, float %197, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 1, float %198, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 0, i8 2, float %199, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 0, float %200, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 1, float %201, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 1, i8 2, float %202, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 0, float %203, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 1, float %204, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 2, i8 2, float %205, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 0, float %206, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 1, float %207, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 3, i32 3, i8 2, float %208, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 0, i8 0, float %230, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 1, i8 0, float %232, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 2, i8 0, float %234, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 0, i8 1, float %236, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 1, i8 1, float %238, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 4, i32 2, i8 1, float %240, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  call void @dx.op.storeVertexOutput.f32(i32 171, i32 5, i32 0, i8 0, float %242, i32 %5)  ; StoreVertexOutput(outputSigId,rowIndex,colIndex,value,vertexIndex)
  %243 = add i32 %5, 1
  br label %4
}

attributes #0 = { nounwind readonly }
attributes #1 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 5}
!2 = !{i32 1, i32 8}
!3 = !{!"ms", i32 6, i32 5}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[3 x i32] [i32 0, i32 54, i32 22]}
!8 = !{void ()* @draws, !"draws", !9, !4, !29}
!9 = !{null, !10, !26}
!10 = !{!11, !14, !17, !19, !20, !23}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{i32 1, !"ONE", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 1, i8 0, !16}
!15 = !{i32 0, i32 1}
!16 = !{i32 3, i32 7}
!17 = !{i32 2, !"ROWS", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 3, i8 0, !16}
!18 = !{i32 0, i32 1, i32 2, i32 3}
!19 = !{i32 3, !"PART", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 7, i8 0, !16}
!20 = !{i32 4, !"PART", i8 9, i8 0, !21, i8 2, i32 3, i8 2, i32 11, i8 0, !22}
!21 = !{i32 4, i32 5, i32 6}
!22 = !{i32 3, i32 3}
!23 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 1, i8 1, i32 1, i8 3, !25}
!24 = !{i32 7}
!25 = !{i32 3, i32 1}
!26 = !{!27}
!27 = !{i32 0, !"COLUMNS", i8 9, i8 0, !28, i8 1, i32 6, i8 2, i32 0, i8 0, !22}
!28 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!29 = !{i32 9, !30}
!30 = !{!31, i32 3, i32 2, i32 2, i32 212}
!31 = !{i32 1, i32 1, i32 1}
