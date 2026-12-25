target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @vertices() {
  %1 = alloca [6 x float], align 4
  %2 = alloca [12 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = alloca [6 x float], align 4
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 1, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 1, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 1, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 2, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 2, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 2, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 3, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 3, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 3, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 0
  store float 0.000000e+00, float* %19, align 4
  %20 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 1
  store float 0.000000e+00, float* %20, align 4
  %21 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 2
  store float 0.000000e+00, float* %21, align 4
  %22 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 3
  store float 0.000000e+00, float* %22, align 4
  %23 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 4
  store float 0.000000e+00, float* %23, align 4
  %24 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 5
  store float 0.000000e+00, float* %24, align 4
  %25 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 0
  store float 0.000000e+00, float* %25, align 4
  %26 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 1
  store float 0.000000e+00, float* %26, align 4
  %27 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 2
  store float 0.000000e+00, float* %27, align 4
  %28 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 3
  store float 0.000000e+00, float* %28, align 4
  %29 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 4
  store float 0.000000e+00, float* %29, align 4
  %30 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 5
  store float 0.000000e+00, float* %30, align 4
  %31 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 6
  store float 0.000000e+00, float* %31, align 4
  %32 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 7
  store float 0.000000e+00, float* %32, align 4
  %33 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 8
  store float 0.000000e+00, float* %33, align 4
  %34 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 9
  store float 0.000000e+00, float* %34, align 4
  %35 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 10
  store float 0.000000e+00, float* %35, align 4
  %36 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 11
  store float 0.000000e+00, float* %36, align 4
  %37 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float 0.000000e+00, float* %37, align 4
  %38 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float 0.000000e+00, float* %38, align 4
  %39 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float 0.000000e+00, float* %39, align 4
  %40 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float 0.000000e+00, float* %40, align 4
  %41 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float 0.000000e+00, float* %41, align 4
  %42 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float 0.000000e+00, float* %42, align 4
  %43 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float 0.000000e+00, float* %43, align 4
  %44 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float 0.000000e+00, float* %44, align 4
  %45 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float 0.000000e+00, float* %45, align 4
  %46 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float 0.000000e+00, float* %46, align 4
  %47 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float 0.000000e+00, float* %47, align 4
  %48 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float 0.000000e+00, float* %48, align 4
  %49 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 0
  store float 0.000000e+00, float* %49, align 4
  %50 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 1
  store float 0.000000e+00, float* %50, align 4
  %51 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 2
  store float 0.000000e+00, float* %51, align 4
  %52 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 3
  store float 0.000000e+00, float* %52, align 4
  %53 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 4
  store float 0.000000e+00, float* %53, align 4
  %54 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 5
  store float 0.000000e+00, float* %54, align 4
  store float %12, float* %19, align 4
  store float %13, float* %20, align 4
  store float %14, float* %21, align 4
  store float %15, float* %22, align 4
  store float %16, float* %23, align 4
  store float %17, float* %24, align 4
  store float %6, float* %25, align 4
  store float %7, float* %26, align 4
  store float %8, float* %27, align 4
  store float %9, float* %28, align 4
  store float %10, float* %29, align 4
  store float %11, float* %30, align 4
  store float %12, float* %31, align 4
  store float %13, float* %32, align 4
  store float %14, float* %33, align 4
  store float %15, float* %34, align 4
  store float %16, float* %35, align 4
  store float %17, float* %36, align 4
  store float %6, float* %37, align 4
  store float %7, float* %38, align 4
  store float %8, float* %39, align 4
  store float %9, float* %40, align 4
  store float %10, float* %41, align 4
  store float %11, float* %42, align 4
  store float %12, float* %43, align 4
  store float %13, float* %44, align 4
  store float %14, float* %45, align 4
  store float %15, float* %46, align 4
  store float %16, float* %47, align 4
  store float %17, float* %48, align 4
  store float %12, float* %49, align 4
  store float %13, float* %50, align 4
  store float %14, float* %51, align 4
  store float %15, float* %52, align 4
  store float %16, float* %53, align 4
  store float %17, float* %54, align 4
  %55 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %5, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %56 = extractvalue %dx.types.CBufRet.i32 %55, 0
  %57 = extractvalue %dx.types.CBufRet.i32 %55, 1
  %58 = mul i32 %56, 3
  %59 = add i32 %58, 1
  %60 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 %59
  store float 3.000000e+00, float* %60, align 4
  %61 = mul i32 %57, 6
  %62 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %61
  store float 1.000000e+00, float* %62, align 4
  %63 = add i32 %61, 1
  %64 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %63
  store float 2.000000e+00, float* %64, align 4
  %65 = add i32 %61, 2
  %66 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %65
  store float 3.000000e+00, float* %66, align 4
  %67 = mul i32 %57, 2
  %68 = add i32 %67, %56
  %69 = mul i32 %68, 3
  %70 = add i32 %69, 2
  %71 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %70
  %72 = load float, float* %71, align 4
  %73 = fadd fast float %72, 1.000000e+00
  store float %73, float* %71, align 4
  %74 = add i32 %58, 2
  %75 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 %74
  %76 = load float, float* %75, align 4
  %77 = fmul fast float %76, 2.000000e+00
  store float %77, float* %75, align 4
  %78 = mul i32 %56, 6
  %79 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %78
  %80 = load float, float* %79, align 4
  %81 = add i32 %78, 1
  %82 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %81
  %83 = load float, float* %82, align 4
  %84 = add i32 %78, 2
  %85 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %84
  %86 = load float, float* %85, align 4
  %87 = add i32 %78, 3
  %88 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %87
  %89 = load float, float* %88, align 4
  %90 = add i32 %78, 4
  %91 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %90
  %92 = load float, float* %91, align 4
  %93 = add i32 %78, 5
  %94 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %93
  %95 = load float, float* %94, align 4
  %96 = load float, float* %19, align 4
  %97 = load float, float* %20, align 4
  %98 = load float, float* %21, align 4
  %99 = load float, float* %22, align 4
  %100 = load float, float* %23, align 4
  %101 = load float, float* %24, align 4
  %102 = load float, float* %25, align 4
  %103 = load float, float* %26, align 4
  %104 = load float, float* %27, align 4
  %105 = load float, float* %28, align 4
  %106 = load float, float* %29, align 4
  %107 = load float, float* %30, align 4
  %108 = load float, float* %31, align 4
  %109 = load float, float* %32, align 4
  %110 = load float, float* %33, align 4
  %111 = load float, float* %34, align 4
  %112 = load float, float* %35, align 4
  %113 = load float, float* %36, align 4
  %114 = load float, float* %37, align 4
  %115 = load float, float* %38, align 4
  %116 = load float, float* %39, align 4
  %117 = load float, float* %40, align 4
  %118 = load float, float* %41, align 4
  %119 = load float, float* %42, align 4
  %120 = load float, float* %43, align 4
  %121 = load float, float* %44, align 4
  %122 = load float, float* %45, align 4
  %123 = load float, float* %46, align 4
  %124 = load float, float* %47, align 4
  %125 = load float, float* %48, align 4
  %126 = load float, float* %49, align 4
  %127 = load float, float* %50, align 4
  %128 = load float, float* %51, align 4
  %129 = load float, float* %52, align 4
  %130 = load float, float* %53, align 4
  %131 = load float, float* %54, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %96)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %97)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %98)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %99)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %100)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %101)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %102)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %103)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %104)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %105)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %106)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %107)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %108)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %109)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %110)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %111)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %112)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %113)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %114)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %115)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %116)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %117)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %118)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %119)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %120)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %121)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %122)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %123)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %124)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %125)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %6)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %7)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %9)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %10)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %11)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %126)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %127)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %128)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %129)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %130)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %131)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %80)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %83)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %86)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %89)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %92)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %95)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %18)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"vs", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[53 x i32] [i32 17, i32 67, i32 -143167488, i32 1258495, i32 0, i32 -143167488, i32 2307071, i32 0, i32 -143167488, i32 4404223, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 16987135, i32 0, i32 -143167488, i32 33764351, i32 0, i32 -143167488, i32 67318783, i32 0, i32 0, i32 0, i32 0, i32 -143165584, i32 1879258111, i32 7, i32 -143165584, i32 1879258111, i32 7, i32 -143165584, i32 1879258111, i32 7, i32 0, i32 0, i32 0, i32 -143165584, i32 1879258111, i32 7, i32 -143165584, i32 1879258111, i32 7, i32 -143165584, i32 1879258111, i32 7, i32 0, i32 0, i32 0, i32 143, i32 0, i32 0]}
!8 = !{void ()* @vertices, !"vertices", !9, !4, null}
!9 = !{!10, !17, null}
!10 = !{!11, !14}
!11 = !{i32 0, !"A", i8 9, i8 0, !12, i8 0, i32 4, i8 3, i32 0, i8 0, !13}
!12 = !{i32 0, i32 1, i32 2, i32 3}
!13 = !{i32 3, i32 7}
!14 = !{i32 1, !"N", i8 9, i8 0, !15, i8 0, i32 1, i8 1, i32 4, i8 0, !16}
!15 = !{i32 0}
!16 = !{i32 3, i32 1}
!17 = !{!18, !20, !22, !23, !26, !27, !29}
!18 = !{i32 0, !"SV_Position", i8 9, i8 3, !15, i8 4, i32 1, i8 4, i32 0, i8 0, !19}
!19 = !{i32 3, i32 15}
!20 = !{i32 1, !"ONE", i8 9, i8 0, !21, i8 2, i32 2, i8 3, i32 1, i8 0, !13}
!21 = !{i32 0, i32 1}
!22 = !{i32 2, !"ROWS", i8 9, i8 0, !12, i8 2, i32 4, i8 3, i32 3, i8 0, !13}
!23 = !{i32 3, !"COLUMNS", i8 9, i8 0, !24, i8 2, i32 6, i8 2, i32 7, i8 0, !25}
!24 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!25 = !{i32 3, i32 3}
!26 = !{i32 4, !"PART", i8 9, i8 0, !12, i8 2, i32 4, i8 3, i32 13, i8 0, !13}
!27 = !{i32 5, !"PART", i8 9, i8 0, !28, i8 2, i32 3, i8 2, i32 7, i8 2, !25}
!28 = !{i32 4, i32 5, i32 6}
!29 = !{i32 6, !"PART", i8 9, i8 0, !30, i8 2, i32 1, i8 1, i32 1, i8 3, !16}
!30 = !{i32 7}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

; Function Attrs: nounwind
declare void @dx.op.emitStream(i32, i8) #2

; Function Attrs: nounwind
declare void @dx.op.cutStream(i32, i8) #2

define void @copies() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = alloca [6 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = alloca [12 x float], align 4
  %5 = alloca [6 x float], align 4
  %6 = alloca [12 x float], align 4
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %20 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %21 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %22 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %23 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %24 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %25 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %26 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %27 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %28 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %29 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %30 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %31 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %32 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %33 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %34 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %35 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %36 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %37 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %38 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %39 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %40 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 2, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %41 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %42 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 1, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %43 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %44 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 0, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %45 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 1, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %46 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 1, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %47 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 0)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %48 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %49 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %50 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %51 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %52 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %53 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %54 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %55 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %56 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %57 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %58 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %59 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %60 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %61 = extractvalue %dx.types.CBufRet.i32 %60, 0
  %62 = extractvalue %dx.types.CBufRet.i32 %60, 1
  %63 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %64 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %65 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %66 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %67 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %68 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %69 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %70 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %71 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %72 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %73 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %74 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %75 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %76 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %77 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %78 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %79 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %80 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %81 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %82 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %83 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %84 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %85 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %86 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %87 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %88 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %89 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %90 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %91 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %92 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %93 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %94 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %95 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %96 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %97 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %98 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %99 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %100 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %101 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %102 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %103 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %104 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %105 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %106 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %107 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %108 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 2, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %109 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 %62)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %110 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 0
  store float %67, float* %110, align 4
  %111 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 1
  store float %68, float* %111, align 4
  %112 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 2
  store float %69, float* %112, align 4
  %113 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 3
  store float %70, float* %113, align 4
  %114 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 4
  store float %71, float* %114, align 4
  %115 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 5
  store float %72, float* %115, align 4
  %116 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float %73, float* %116, align 4
  %117 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float %74, float* %117, align 4
  %118 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float %75, float* %118, align 4
  %119 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float %76, float* %119, align 4
  %120 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float %77, float* %120, align 4
  %121 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float %78, float* %121, align 4
  %122 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float %79, float* %122, align 4
  %123 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float %80, float* %123, align 4
  %124 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float %81, float* %124, align 4
  %125 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float %82, float* %125, align 4
  %126 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float %83, float* %126, align 4
  %127 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float %84, float* %127, align 4
  %128 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 0
  store float %85, float* %128, align 4
  %129 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 1
  store float %86, float* %129, align 4
  %130 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 2
  store float %87, float* %130, align 4
  %131 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 3
  store float %88, float* %131, align 4
  %132 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 4
  store float %89, float* %132, align 4
  %133 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 5
  store float %90, float* %133, align 4
  %134 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 6
  store float %91, float* %134, align 4
  %135 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 7
  store float %92, float* %135, align 4
  %136 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 8
  store float %93, float* %136, align 4
  %137 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 9
  store float %94, float* %137, align 4
  %138 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 10
  store float %95, float* %138, align 4
  %139 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 11
  store float %96, float* %139, align 4
  %140 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 0
  store float %103, float* %140, align 4
  %141 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 1
  store float %104, float* %141, align 4
  %142 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 2
  store float %105, float* %142, align 4
  %143 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 3
  store float %106, float* %143, align 4
  %144 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 4
  store float %107, float* %144, align 4
  %145 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 5
  store float %108, float* %145, align 4
  %146 = mul i32 %61, 3
  %147 = add i32 %146, 1
  %148 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 %147
  store float 3.000000e+00, float* %148, align 4
  %149 = mul i32 %62, 6
  %150 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %149
  store float 1.000000e+00, float* %150, align 4
  %151 = add i32 %149, 1
  %152 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %151
  store float 2.000000e+00, float* %152, align 4
  %153 = add i32 %149, 2
  %154 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %153
  store float 3.000000e+00, float* %154, align 4
  %155 = mul i32 %62, 2
  %156 = add i32 %155, %61
  %157 = mul i32 %156, 3
  %158 = add i32 %157, 2
  %159 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %158
  %160 = load float, float* %159, align 4
  %161 = fadd fast float %160, 1.000000e+00
  store float %161, float* %159, align 4
  %162 = add i32 %146, 2
  %163 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 %162
  %164 = load float, float* %163, align 4
  %165 = fmul fast float %164, 2.000000e+00
  store float %165, float* %163, align 4
  %166 = mul i32 %61, 6
  %167 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %166
  %168 = load float, float* %167, align 4
  %169 = add i32 %166, 1
  %170 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %169
  %171 = load float, float* %170, align 4
  %172 = add i32 %166, 2
  %173 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %172
  %174 = load float, float* %173, align 4
  %175 = add i32 %166, 3
  %176 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %175
  %177 = load float, float* %176, align 4
  %178 = add i32 %166, 4
  %179 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %178
  %180 = load float, float* %179, align 4
  %181 = add i32 %166, 5
  %182 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %181
  %183 = load float, float* %182, align 4
  %184 = load float, float* %110, align 4
  %185 = load float, float* %111, align 4
  %186 = load float, float* %112, align 4
  %187 = load float, float* %113, align 4
  %188 = load float, float* %114, align 4
  %189 = load float, float* %115, align 4
  %190 = load float, float* %116, align 4
  %191 = load float, float* %117, align 4
  %192 = load float, float* %118, align 4
  %193 = load float, float* %119, align 4
  %194 = load float, float* %120, align 4
  %195 = load float, float* %121, align 4
  %196 = load float, float* %122, align 4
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
  %209 = load float, float* %135, align 4
  %210 = load float, float* %136, align 4
  %211 = load float, float* %137, align 4
  %212 = load float, float* %138, align 4
  %213 = load float, float* %139, align 4
  %214 = load float, float* %140, align 4
  %215 = load float, float* %141, align 4
  %216 = load float, float* %142, align 4
  %217 = load float, float* %143, align 4
  %218 = load float, float* %144, align 4
  %219 = load float, float* %145, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %63)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %64)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %65)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %66)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %184)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %185)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %186)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %187)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %188)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %189)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %190)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %191)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %192)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %193)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %194)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %195)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %196)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %197)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %198)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %199)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %200)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %201)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %202)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %203)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %204)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %205)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %206)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %207)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %208)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %209)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %210)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %211)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %212)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %213)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %97)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %98)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %99)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %100)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %101)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %102)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %214)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %215)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %216)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %217)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %218)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %219)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %168)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %171)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %174)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %177)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %180)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %183)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %109)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.emitStream(i32 97, i8 0)  ; EmitStream(streamId)
  %220 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 0
  store float %17, float* %220, align 4
  %221 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 1
  store float %18, float* %221, align 4
  %222 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 2
  store float %19, float* %222, align 4
  %223 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 3
  store float %20, float* %223, align 4
  %224 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 4
  store float %21, float* %224, align 4
  %225 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 5
  store float %22, float* %225, align 4
  %226 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 6
  store float %23, float* %226, align 4
  %227 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 7
  store float %24, float* %227, align 4
  %228 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 8
  store float %25, float* %228, align 4
  %229 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 9
  store float %26, float* %229, align 4
  %230 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 10
  store float %27, float* %230, align 4
  %231 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 11
  store float %28, float* %231, align 4
  %232 = icmp eq i32 %62, 0
  %233 = select i1 %232, float %48, float %54
  %234 = select i1 %232, float %49, float %55
  %235 = select i1 %232, float %50, float %56
  %236 = select i1 %232, float %51, float %57
  %237 = select i1 %232, float %52, float %58
  %238 = select i1 %232, float %53, float %59
  %239 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %166
  store float %233, float* %239, align 4
  %240 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %169
  store float %234, float* %240, align 4
  %241 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %172
  store float %235, float* %241, align 4
  %242 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %175
  store float %236, float* %242, align 4
  %243 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %178
  store float %237, float* %243, align 4
  %244 = getelementptr [12 x float], [12 x float]* %6, i32 0, i32 %181
  store float %238, float* %244, align 4
  %245 = load float, float* %220, align 4
  %246 = load float, float* %221, align 4
  %247 = load float, float* %222, align 4
  %248 = load float, float* %223, align 4
  %249 = load float, float* %224, align 4
  %250 = load float, float* %225, align 4
  %251 = load float, float* %226, align 4
  %252 = load float, float* %227, align 4
  %253 = load float, float* %228, align 4
  %254 = load float, float* %229, align 4
  %255 = load float, float* %230, align 4
  %256 = load float, float* %231, align 4
  %257 = load float, float* %220, align 4
  %258 = load float, float* %221, align 4
  %259 = load float, float* %222, align 4
  %260 = load float, float* %223, align 4
  %261 = load float, float* %224, align 4
  %262 = load float, float* %225, align 4
  %263 = load float, float* %226, align 4
  %264 = load float, float* %227, align 4
  %265 = load float, float* %228, align 4
  %266 = load float, float* %229, align 4
  %267 = load float, float* %230, align 4
  %268 = load float, float* %231, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %7)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %9)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %10)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %11)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %12)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %13)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %14)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %15)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %16)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %257)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %258)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %259)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %260)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %261)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %262)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %263)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %264)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %265)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %266)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %267)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %268)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %245)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %246)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %247)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %248)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %249)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %250)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %251)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %252)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %253)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %254)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %255)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %256)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %29)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %30)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %31)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %32)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %33)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %34)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %35)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %36)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %37)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %38)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %39)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %40)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %41)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %42)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %43)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %44)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %45)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %46)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %47)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.emitStream(i32 97, i8 0)  ; EmitStream(streamId)
  call void @dx.op.cutStream(i32 98, i8 0)  ; CutStream(streamId)
  %269 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %270 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %271 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %272 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %273 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %274 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %275 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %276 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %277 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %278 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %279 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %280 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %281 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %282 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %283 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %284 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %285 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %286 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %287 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %288 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %289 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %290 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %291 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %292 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %293 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %294 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %295 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %296 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %297 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %298 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %299 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %300 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %301 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %302 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %303 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %304 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %305 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %306 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %307 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %308 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %309 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %310 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %311 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %312 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %313 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %314 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 2, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %315 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %316 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 1, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %317 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %318 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 0, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %319 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 1, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %320 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 1, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %321 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 %61)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %269)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %270)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %271)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %272)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %273)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %274)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %275)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %276)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %277)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %278)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %279)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %280)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %281)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %282)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %283)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %284)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %285)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %286)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %287)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %288)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %289)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %290)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %291)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %292)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %293)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %294)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %295)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %296)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %297)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %298)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %299)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %300)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %301)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %302)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %303)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %304)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %305)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %306)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %307)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %308)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %309)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %310)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %311)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %312)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %313)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %314)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %315)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %316)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %317)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %318)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %319)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %320)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %321)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.emitStream(i32 97, i8 0)  ; EmitStream(streamId)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"gs", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[206 x i32] [i32 67, i32 67, i32 1, i32 0, i32 0, i32 2, i32 0, i32 0, i32 4, i32 0, i32 0, i32 8, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 128, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 0, i32 0, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 0, i32 0, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 0, i32 0, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 0, i32 0, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 930574336, i32 209715, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 1073741824, i32 0, i32 0, i32 -2147483648, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 4, i32 0, i32 0, i32 8, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 64, i32 0, i32 0, i32 128, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1048576, i32 0, i32 0, i32 2097152, i32 0, i32 0, i32 4194304, i32 0, i32 0, i32 0, i32 0, i32 0, i32 16777216, i32 0, i32 0, i32 33554432, i32 0, i32 0, i32 67108864, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 0, i32 0]}
!8 = !{void ()* @copies, !"copies", !9, !4, !28}
!9 = !{!10, !10, null}
!10 = !{!11, !14, !17, !19, !22, !23, !25}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{i32 1, !"ONE", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 1, i8 0, !16}
!15 = !{i32 0, i32 1}
!16 = !{i32 3, i32 7}
!17 = !{i32 2, !"ROWS", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 3, i8 0, !16}
!18 = !{i32 0, i32 1, i32 2, i32 3}
!19 = !{i32 3, !"COLUMNS", i8 9, i8 0, !20, i8 2, i32 6, i8 2, i32 7, i8 0, !21}
!20 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!21 = !{i32 3, i32 3}
!22 = !{i32 4, !"PART", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 13, i8 0, !16}
!23 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, !21}
!24 = !{i32 4, i32 5, i32 6}
!25 = !{i32 6, !"PART", i8 9, i8 0, !26, i8 2, i32 1, i8 1, i32 1, i8 3, !27}
!26 = !{i32 7}
!27 = !{i32 3, i32 1}
!28 = !{i32 1, !29}
!29 = !{i32 2, i32 4, i32 1, i32 3, i32 1}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @colors() {
  %1 = alloca [12 x float], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %4 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %5 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %20 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %21 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %22 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %23 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %24 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %25 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %26 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %27 = call float @dx.op.loadInput.f32(i32 4, i32 5, i32 2, i8 1, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %28 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 undef)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %29 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 0
  store float %8, float* %29, align 4
  %30 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 1
  store float %9, float* %30, align 4
  %31 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 2
  store float %10, float* %31, align 4
  %32 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 3
  store float %11, float* %32, align 4
  %33 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 4
  store float %12, float* %33, align 4
  %34 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 5
  store float %13, float* %34, align 4
  %35 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 6
  store float %14, float* %35, align 4
  %36 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 7
  store float %15, float* %36, align 4
  %37 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 8
  store float %16, float* %37, align 4
  %38 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 9
  store float %17, float* %38, align 4
  %39 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 10
  store float %18, float* %39, align 4
  %40 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 11
  store float %19, float* %40, align 4
  %41 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %42 = extractvalue %dx.types.CBufRet.i32 %41, 0
  %43 = extractvalue %dx.types.CBufRet.i32 %41, 1
  %44 = mul i32 %42, 6
  %45 = add i32 %44, 1
  %46 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 %45
  store float 7.000000e+00, float* %46, align 4
  %47 = icmp eq i32 %42, 0
  %48 = select i1 %47, float %4, float %6
  %49 = select i1 %47, float %5, float %7
  %50 = icmp eq i32 %43, 0
  %51 = select i1 %50, float %48, float %49
  %52 = fmul fast float 1.000000e+01, %51
  %53 = fadd fast float %3, %52
  %54 = select i1 %50, float %9, float %15
  %55 = select i1 %50, float %12, float %18
  %56 = select i1 %47, float %54, float %55
  %57 = fmul fast float 1.000000e+02, %56
  %58 = fadd fast float %53, %57
  %59 = select i1 %50, float %21, float %24
  %60 = select i1 %47, float %26, float %27
  %61 = fadd fast float %59, %60
  %62 = fmul fast float 1.000000e+03, %61
  %63 = fadd fast float %58, %62
  %64 = fadd fast float %63, %28
  %65 = mul i32 %43, 6
  %66 = add i32 %65, %42
  %67 = add i32 %66, 3
  %68 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 %67
  %69 = load float, float* %68, align 4
  %70 = select i1 %47, float %20, float %23
  %71 = select i1 %47, float %22, float %25
  %72 = select i1 %50, float %70, float %71
  %73 = select i1 %47, float %6, float %7
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %64)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %69)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %72)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %73)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ps", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[69 x i32] [i32 67, i32 4, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1, i32 0, i32 1, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1, i32 0, i32 0, i32 0, i32 1, i32 0, i32 0, i32 0, i32 9, i32 0, i32 0, i32 0, i32 9, i32 0, i32 2, i32 2, i32 0, i32 0, i32 3, i32 3, i32 0, i32 0, i32 2, i32 2, i32 1, i32 1, i32 2, i32 2, i32 0, i32 0, i32 3, i32 3, i32 0, i32 0, i32 2, i32 2, i32 0, i32 0, i32 0, i32 4, i32 0, i32 0, i32 1, i32 4, i32 0, i32 0, i32 0, i32 4, i32 0, i32 0, i32 1, i32 4, i32 0]}
!8 = !{void ()* @colors, !"colors", !9, !4, null}
!9 = !{!10, !28, null}
!10 = !{!11, !13, !16, !19, !22, !23, !25}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, null}
!12 = !{i32 0}
!13 = !{i32 1, !"ONE", i8 9, i8 0, !14, i8 2, i32 2, i8 3, i32 1, i8 0, !15}
!14 = !{i32 0, i32 1}
!15 = !{i32 3, i32 2}
!16 = !{i32 2, !"ROWS", i8 9, i8 0, !17, i8 2, i32 4, i8 3, i32 3, i8 0, !18}
!17 = !{i32 0, i32 1, i32 2, i32 3}
!18 = !{i32 3, i32 4}
!19 = !{i32 3, !"COLUMNS", i8 9, i8 0, !20, i8 2, i32 6, i8 2, i32 7, i8 0, !21}
!20 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!21 = !{i32 3, i32 3}
!22 = !{i32 4, !"PART", i8 9, i8 0, !17, i8 2, i32 4, i8 3, i32 13, i8 0, !21}
!23 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, !21}
!24 = !{i32 4, i32 5, i32 6}
!25 = !{i32 6, !"PART", i8 9, i8 0, !26, i8 2, i32 1, i8 1, i32 1, i8 3, !27}
!26 = !{i32 7}
!27 = !{i32 3, i32 1}
!28 = !{!29}
!29 = !{i32 0, !"SV_Target", i8 9, i8 16, !12, i8 0, i32 1, i8 4, i32 0, i8 0, !30}
!30 = !{i32 3, i32 15}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readnone
declare i32 @dx.op.outputControlPointID.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

; Function Attrs: nounwind
declare void @dx.op.storePatchConstant.f32(i32, i32, i32, i8, float) #2

define void @points() {
  %1 = alloca [6 x float], align 4
  %2 = alloca [12 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = alloca [6 x float], align 4
  %5 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %6 = call i32 @dx.op.outputControlPointID.i32(i32 107)  ; OutputControlPointID()
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %20 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %21 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %22 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %23 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %24 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %25 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %26 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %27 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %28 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %29 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %30 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %31 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %32 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %33 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %34 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %35 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %36 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %37 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %38 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %39 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %40 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %41 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %42 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %43 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %44 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %45 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %46 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %47 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %48 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %49 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %50 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %51 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %52 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 2, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %53 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 %6)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %54 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 0
  store float %11, float* %54, align 4
  %55 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 1
  store float %12, float* %55, align 4
  %56 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 2
  store float %13, float* %56, align 4
  %57 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 3
  store float %14, float* %57, align 4
  %58 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 4
  store float %15, float* %58, align 4
  %59 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 5
  store float %16, float* %59, align 4
  %60 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 0
  store float %17, float* %60, align 4
  %61 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 1
  store float %18, float* %61, align 4
  %62 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 2
  store float %19, float* %62, align 4
  %63 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 3
  store float %20, float* %63, align 4
  %64 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 4
  store float %21, float* %64, align 4
  %65 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 5
  store float %22, float* %65, align 4
  %66 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 6
  store float %23, float* %66, align 4
  %67 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 7
  store float %24, float* %67, align 4
  %68 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 8
  store float %25, float* %68, align 4
  %69 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 9
  store float %26, float* %69, align 4
  %70 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 10
  store float %27, float* %70, align 4
  %71 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 11
  store float %28, float* %71, align 4
  %72 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float %29, float* %72, align 4
  %73 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float %30, float* %73, align 4
  %74 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float %31, float* %74, align 4
  %75 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float %32, float* %75, align 4
  %76 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float %33, float* %76, align 4
  %77 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float %34, float* %77, align 4
  %78 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float %35, float* %78, align 4
  %79 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float %36, float* %79, align 4
  %80 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float %37, float* %80, align 4
  %81 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float %38, float* %81, align 4
  %82 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float %39, float* %82, align 4
  %83 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float %40, float* %83, align 4
  %84 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 0
  store float %47, float* %84, align 4
  %85 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 1
  store float %48, float* %85, align 4
  %86 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 2
  store float %49, float* %86, align 4
  %87 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 3
  store float %50, float* %87, align 4
  %88 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 4
  store float %51, float* %88, align 4
  %89 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 5
  store float %52, float* %89, align 4
  %90 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %5, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %91 = extractvalue %dx.types.CBufRet.i32 %90, 0
  %92 = extractvalue %dx.types.CBufRet.i32 %90, 1
  %93 = mul i32 %91, 3
  %94 = add i32 %93, 1
  %95 = getelementptr [6 x float], [6 x float]* %1, i32 0, i32 %94
  store float 3.000000e+00, float* %95, align 4
  %96 = mul i32 %92, 6
  %97 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %96
  store float 1.000000e+00, float* %97, align 4
  %98 = add i32 %96, 1
  %99 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %98
  store float 2.000000e+00, float* %99, align 4
  %100 = add i32 %96, 2
  %101 = getelementptr [12 x float], [12 x float]* %2, i32 0, i32 %100
  store float 3.000000e+00, float* %101, align 4
  %102 = mul i32 %92, 2
  %103 = add i32 %102, %91
  %104 = mul i32 %103, 3
  %105 = add i32 %104, 2
  %106 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %105
  %107 = load float, float* %106, align 4
  %108 = fadd fast float %107, 1.000000e+00
  store float %108, float* %106, align 4
  %109 = add i32 %93, 2
  %110 = getelementptr [6 x float], [6 x float]* %4, i32 0, i32 %109
  %111 = load float, float* %110, align 4
  %112 = fmul fast float %111, 2.000000e+00
  store float %112, float* %110, align 4
  %113 = mul i32 %91, 6
  %114 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %113
  %115 = load float, float* %114, align 4
  %116 = add i32 %113, 1
  %117 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %116
  %118 = load float, float* %117, align 4
  %119 = add i32 %113, 2
  %120 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %119
  %121 = load float, float* %120, align 4
  %122 = add i32 %113, 3
  %123 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %122
  %124 = load float, float* %123, align 4
  %125 = add i32 %113, 4
  %126 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %125
  %127 = load float, float* %126, align 4
  %128 = add i32 %113, 5
  %129 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %128
  %130 = load float, float* %129, align 4
  %131 = load float, float* %54, align 4
  %132 = load float, float* %55, align 4
  %133 = load float, float* %56, align 4
  %134 = load float, float* %57, align 4
  %135 = load float, float* %58, align 4
  %136 = load float, float* %59, align 4
  %137 = load float, float* %60, align 4
  %138 = load float, float* %61, align 4
  %139 = load float, float* %62, align 4
  %140 = load float, float* %63, align 4
  %141 = load float, float* %64, align 4
  %142 = load float, float* %65, align 4
  %143 = load float, float* %66, align 4
  %144 = load float, float* %67, align 4
  %145 = load float, float* %68, align 4
  %146 = load float, float* %69, align 4
  %147 = load float, float* %70, align 4
  %148 = load float, float* %71, align 4
  %149 = load float, float* %72, align 4
  %150 = load float, float* %73, align 4
  %151 = load float, float* %74, align 4
  %152 = load float, float* %75, align 4
  %153 = load float, float* %76, align 4
  %154 = load float, float* %77, align 4
  %155 = load float, float* %78, align 4
  %156 = load float, float* %79, align 4
  %157 = load float, float* %80, align 4
  %158 = load float, float* %81, align 4
  %159 = load float, float* %82, align 4
  %160 = load float, float* %83, align 4
  %161 = load float, float* %84, align 4
  %162 = load float, float* %85, align 4
  %163 = load float, float* %86, align 4
  %164 = load float, float* %87, align 4
  %165 = load float, float* %88, align 4
  %166 = load float, float* %89, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %7)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %8)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %9)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %10)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %131)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %132)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %133)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %134)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %135)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %136)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %137)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %138)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %139)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %140)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %141)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %142)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %143)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %144)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %145)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %146)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %147)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %148)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %149)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %150)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %151)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %152)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %153)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %154)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %155)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %156)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %157)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %158)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %159)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %160)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %41)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %42)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %43)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %44)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %45)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %46)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %161)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %162)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %163)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %164)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %165)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %166)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %115)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %118)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %121)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %124)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %127)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %130)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %53)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

define void @factors() {
  %1 = alloca [12 x float], align 4
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %2, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %4 = extractvalue %dx.types.CBufRet.i32 %3, 0
  %5 = extractvalue %dx.types.CBufRet.i32 %3, 1
  %6 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %7 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %8 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %9 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %10 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %11 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %12 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %13 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %14 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %15 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %16 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %17 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 %4)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %18 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 0
  store float %6, float* %18, align 4
  %19 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 1
  store float %7, float* %19, align 4
  %20 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 2
  store float %8, float* %20, align 4
  %21 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 3
  store float %9, float* %21, align 4
  %22 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 4
  store float %10, float* %22, align 4
  %23 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 5
  store float %11, float* %23, align 4
  %24 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 6
  store float %12, float* %24, align 4
  %25 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 7
  store float %13, float* %25, align 4
  %26 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 8
  store float %14, float* %26, align 4
  %27 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 9
  store float %15, float* %27, align 4
  %28 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 10
  store float %16, float* %28, align 4
  %29 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 11
  store float %17, float* %29, align 4
  %30 = mul i32 %5, 6
  %31 = add i32 %30, 3
  %32 = getelementptr [12 x float], [12 x float]* %1, i32 0, i32 %31
  store float 5.000000e+00, float* %32, align 4
  %33 = load float, float* %18, align 4
  %34 = load float, float* %19, align 4
  %35 = load float, float* %20, align 4
  %36 = load float, float* %21, align 4
  %37 = load float, float* %22, align 4
  %38 = load float, float* %23, align 4
  %39 = load float, float* %24, align 4
  %40 = load float, float* %25, align 4
  %41 = load float, float* %26, align 4
  %42 = load float, float* %27, align 4
  %43 = load float, float* %28, align 4
  %44 = load float, float* %29, align 4
  call void @dx.op.storePatchConstant.f32(i32 106, i32 0, i32 0, i8 0, float 1.000000e+00)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 0, i32 1, i8 0, float 2.000000e+00)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 0, i32 2, i8 0, float 3.000000e+00)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 1, i32 0, i8 0, float 1.000000e+00)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 0, i8 0, float %33)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 0, i8 1, float %34)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 0, i8 2, float %35)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 1, i8 0, float %36)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 1, i8 1, float %37)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 1, i8 2, float %38)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 2, i8 0, float %39)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 2, i8 1, float %40)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 2, i8 2, float %41)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 3, i8 0, float %42)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 3, i8 1, float %43)  ; StorePatchConstant(outputSigID,row,col,value)
  call void @dx.op.storePatchConstant.f32(i32 106, i32 2, i32 3, i8 2, float %44)  ; StorePatchConstant(outputSigID,row,col,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"hs", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[271 x i32] [i32 67, i32 67, i32 1, i32 0, i32 0, i32 2, i32 0, i32 0, i32 4, i32 0, i32 0, i32 8, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 128, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1048576, i32 0, i32 0, i32 2097152, i32 0, i32 0, i32 4194304, i32 0, i32 0, i32 0, i32 0, i32 0, i32 16777216, i32 0, i32 0, i32 33554432, i32 0, i32 0, i32 67108864, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 31, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 2004287488, i32 2004287488, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0]}
!8 = !{void ()* @points, !"points", !9, !4, !35}
!9 = !{!10, !28, !30}
!10 = !{!11, !14, !17, !19, !22, !23, !25}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{i32 1, !"ONE", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 1, i8 0, !16}
!15 = !{i32 0, i32 1}
!16 = !{i32 3, i32 7}
!17 = !{i32 2, !"ROWS", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 3, i8 0, !16}
!18 = !{i32 0, i32 1, i32 2, i32 3}
!19 = !{i32 3, !"COLUMNS", i8 9, i8 0, !20, i8 2, i32 6, i8 2, i32 7, i8 0, !21}
!20 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!21 = !{i32 3, i32 3}
!22 = !{i32 4, !"PART", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 13, i8 0, !16}
!23 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, null}
!24 = !{i32 4, i32 5, i32 6}
!25 = !{i32 6, !"PART", i8 9, i8 0, !26, i8 2, i32 1, i8 1, i32 1, i8 3, !27}
!26 = !{i32 7}
!27 = !{i32 3, i32 1}
!28 = !{!11, !14, !17, !19, !22, !29, !25}
!29 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, !21}
!30 = !{!31, !33, !34}
!31 = !{i32 0, !"SV_TessFactor", i8 9, i8 25, !32, i8 0, i32 3, i8 1, i32 0, i8 3, !27}
!32 = !{i32 0, i32 1, i32 2}
!33 = !{i32 1, !"SV_InsideTessFactor", i8 9, i8 26, !12, i8 0, i32 1, i8 1, i32 3, i8 0, !27}
!34 = !{i32 2, !"TURNS", i8 9, i8 0, !18, i8 0, i32 4, i8 3, i32 4, i8 0, !16}
!35 = !{i32 3, !36}
!36 = !{void ()* @factors, i32 3, i32 3, i32 2, i32 1, i32 3, float 6.400000e+01}

target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%globalParams = type { [2 x i32] }
%dx.types.Handle = type { i8* }
%dx.types.CBufRet.i32 = type { i32, i32, i32, i32 }

; Function Attrs: nounwind readnone
declare float @dx.op.loadPatchConstant.f32(i32, i32, i32, i8) #0

; Function Attrs: nounwind readnone
declare float @dx.op.loadInput.f32(i32, i32, i32, i8, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32, %dx.types.Handle, i32) #1

; Function Attrs: nounwind
declare void @dx.op.storeOutput.f32(i32, i32, i32, i8, float) #2

define void @surface() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 2, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = alloca [6 x float], align 4
  %3 = alloca [12 x float], align 4
  %4 = alloca [12 x float], align 4
  %5 = alloca [6 x float], align 4
  %6 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 0, i8 0)  ; LoadPatchConstant(inputSigId,row,col)
  %7 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 0, i8 1)  ; LoadPatchConstant(inputSigId,row,col)
  %8 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 0, i8 2)  ; LoadPatchConstant(inputSigId,row,col)
  %9 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 1, i8 0)  ; LoadPatchConstant(inputSigId,row,col)
  %10 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 1, i8 1)  ; LoadPatchConstant(inputSigId,row,col)
  %11 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 1, i8 2)  ; LoadPatchConstant(inputSigId,row,col)
  %12 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 2, i8 0)  ; LoadPatchConstant(inputSigId,row,col)
  %13 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 2, i8 1)  ; LoadPatchConstant(inputSigId,row,col)
  %14 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 2, i8 2)  ; LoadPatchConstant(inputSigId,row,col)
  %15 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 3, i8 0)  ; LoadPatchConstant(inputSigId,row,col)
  %16 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 3, i8 1)  ; LoadPatchConstant(inputSigId,row,col)
  %17 = call float @dx.op.loadPatchConstant.f32(i32 104, i32 2, i32 3, i8 2)  ; LoadPatchConstant(inputSigId,row,col)
  %18 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %19 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %20 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %21 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %22 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %23 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %24 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %25 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %26 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %27 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %28 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %29 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 1)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %30 = call %dx.types.CBufRet.i32 @dx.op.cbufferLoadLegacy.i32(i32 59, %dx.types.Handle %1, i32 0)  ; CBufferLoadLegacy(handle,regIndex)
  %31 = extractvalue %dx.types.CBufRet.i32 %30, 0
  %32 = extractvalue %dx.types.CBufRet.i32 %30, 1
  %33 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %34 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %35 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %36 = call float @dx.op.loadInput.f32(i32 4, i32 0, i32 0, i8 3, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %37 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %38 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %39 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 0, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %40 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %41 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %42 = call float @dx.op.loadInput.f32(i32 4, i32 1, i32 1, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %43 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %44 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %45 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 0, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %46 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %47 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %48 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 1, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %49 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %50 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %51 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 2, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %52 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %53 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %54 = call float @dx.op.loadInput.f32(i32 4, i32 2, i32 3, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %55 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %56 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %57 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %58 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 0, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %59 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 1, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %60 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 2, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %61 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %62 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %63 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %64 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 3, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %65 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 4, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %66 = call float @dx.op.loadInput.f32(i32 4, i32 3, i32 5, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %67 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %68 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %69 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 0, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %70 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %71 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %72 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 1, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %73 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %74 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %75 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 2, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %76 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %77 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 1, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %78 = call float @dx.op.loadInput.f32(i32 4, i32 4, i32 3, i8 2, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %79 = call float @dx.op.loadInput.f32(i32 4, i32 6, i32 0, i8 0, i32 %31)  ; LoadInput(inputSigId,rowIndex,colIndex,gsVertexAxis)
  %80 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 0
  store float %37, float* %80, align 4
  %81 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 1
  store float %38, float* %81, align 4
  %82 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 2
  store float %39, float* %82, align 4
  %83 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 3
  store float %40, float* %83, align 4
  %84 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 4
  store float %41, float* %84, align 4
  %85 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 5
  store float %42, float* %85, align 4
  %86 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 0
  store float %43, float* %86, align 4
  %87 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 1
  store float %44, float* %87, align 4
  %88 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 2
  store float %45, float* %88, align 4
  %89 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 3
  store float %46, float* %89, align 4
  %90 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 4
  store float %47, float* %90, align 4
  %91 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 5
  store float %48, float* %91, align 4
  %92 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 6
  store float %49, float* %92, align 4
  %93 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 7
  store float %50, float* %93, align 4
  %94 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 8
  store float %51, float* %94, align 4
  %95 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 9
  store float %52, float* %95, align 4
  %96 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 10
  store float %53, float* %96, align 4
  %97 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 11
  store float %54, float* %97, align 4
  %98 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 0
  store float %55, float* %98, align 4
  %99 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 1
  store float %56, float* %99, align 4
  %100 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 2
  store float %57, float* %100, align 4
  %101 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 3
  store float %58, float* %101, align 4
  %102 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 4
  store float %59, float* %102, align 4
  %103 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 5
  store float %60, float* %103, align 4
  %104 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 6
  store float %61, float* %104, align 4
  %105 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 7
  store float %62, float* %105, align 4
  %106 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 8
  store float %63, float* %106, align 4
  %107 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 9
  store float %64, float* %107, align 4
  %108 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 10
  store float %65, float* %108, align 4
  %109 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 11
  store float %66, float* %109, align 4
  %110 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 0
  store float %73, float* %110, align 4
  %111 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 1
  store float %74, float* %111, align 4
  %112 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 2
  store float %75, float* %112, align 4
  %113 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 3
  store float %76, float* %113, align 4
  %114 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 4
  store float %77, float* %114, align 4
  %115 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 5
  store float %78, float* %115, align 4
  store float %6, float* %86, align 4
  store float %7, float* %87, align 4
  store float %8, float* %88, align 4
  store float %9, float* %89, align 4
  store float %10, float* %90, align 4
  store float %11, float* %91, align 4
  store float %12, float* %92, align 4
  store float %13, float* %93, align 4
  store float %14, float* %94, align 4
  store float %15, float* %95, align 4
  store float %16, float* %96, align 4
  store float %17, float* %97, align 4
  %116 = icmp eq i32 %31, 0
  %117 = select i1 %116, float %18, float %24
  %118 = select i1 %116, float %19, float %25
  %119 = select i1 %116, float %20, float %26
  %120 = select i1 %116, float %21, float %27
  %121 = select i1 %116, float %22, float %28
  %122 = select i1 %116, float %23, float %29
  %123 = mul i32 %32, 6
  %124 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %123
  store float %117, float* %124, align 4
  %125 = add i32 %123, 1
  %126 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %125
  store float %118, float* %126, align 4
  %127 = add i32 %123, 2
  %128 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %127
  store float %119, float* %128, align 4
  %129 = add i32 %123, 3
  %130 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %129
  store float %120, float* %130, align 4
  %131 = add i32 %123, 4
  %132 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %131
  store float %121, float* %132, align 4
  %133 = add i32 %123, 5
  %134 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %133
  store float %122, float* %134, align 4
  %135 = mul i32 %31, 3
  %136 = add i32 %135, 1
  %137 = getelementptr [6 x float], [6 x float]* %2, i32 0, i32 %136
  store float 3.000000e+00, float* %137, align 4
  %138 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %123
  store float 1.000000e+00, float* %138, align 4
  %139 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %125
  store float 2.000000e+00, float* %139, align 4
  %140 = getelementptr [12 x float], [12 x float]* %3, i32 0, i32 %127
  store float 3.000000e+00, float* %140, align 4
  %141 = mul i32 %32, 2
  %142 = add i32 %141, %31
  %143 = mul i32 %142, 3
  %144 = add i32 %143, 2
  %145 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %144
  %146 = load float, float* %145, align 4
  %147 = fadd fast float %146, 1.000000e+00
  store float %147, float* %145, align 4
  %148 = add i32 %135, 2
  %149 = getelementptr [6 x float], [6 x float]* %5, i32 0, i32 %148
  %150 = load float, float* %149, align 4
  %151 = fmul fast float %150, 2.000000e+00
  store float %151, float* %149, align 4
  %152 = mul i32 %31, 6
  %153 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %152
  %154 = load float, float* %153, align 4
  %155 = add i32 %152, 1
  %156 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %155
  %157 = load float, float* %156, align 4
  %158 = add i32 %152, 2
  %159 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %158
  %160 = load float, float* %159, align 4
  %161 = add i32 %152, 3
  %162 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %161
  %163 = load float, float* %162, align 4
  %164 = add i32 %152, 4
  %165 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %164
  %166 = load float, float* %165, align 4
  %167 = add i32 %152, 5
  %168 = getelementptr [12 x float], [12 x float]* %4, i32 0, i32 %167
  %169 = load float, float* %168, align 4
  %170 = load float, float* %80, align 4
  %171 = load float, float* %81, align 4
  %172 = load float, float* %82, align 4
  %173 = load float, float* %83, align 4
  %174 = load float, float* %84, align 4
  %175 = load float, float* %85, align 4
  %176 = load float, float* %86, align 4
  %177 = load float, float* %87, align 4
  %178 = load float, float* %88, align 4
  %179 = load float, float* %89, align 4
  %180 = load float, float* %90, align 4
  %181 = load float, float* %91, align 4
  %182 = load float, float* %92, align 4
  %183 = load float, float* %93, align 4
  %184 = load float, float* %94, align 4
  %185 = load float, float* %95, align 4
  %186 = load float, float* %96, align 4
  %187 = load float, float* %97, align 4
  %188 = load float, float* %98, align 4
  %189 = load float, float* %99, align 4
  %190 = load float, float* %100, align 4
  %191 = load float, float* %101, align 4
  %192 = load float, float* %102, align 4
  %193 = load float, float* %103, align 4
  %194 = load float, float* %104, align 4
  %195 = load float, float* %105, align 4
  %196 = load float, float* %106, align 4
  %197 = load float, float* %107, align 4
  %198 = load float, float* %108, align 4
  %199 = load float, float* %109, align 4
  %200 = load float, float* %110, align 4
  %201 = load float, float* %111, align 4
  %202 = load float, float* %112, align 4
  %203 = load float, float* %113, align 4
  %204 = load float, float* %114, align 4
  %205 = load float, float* %115, align 4
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 0, float %33)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 1, float %34)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 2, float %35)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 0, i32 0, i8 3, float %36)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 0, float %170)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 1, float %171)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 0, i8 2, float %172)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 0, float %173)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 1, float %174)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 1, i32 1, i8 2, float %175)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 0, float %176)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 1, float %177)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 0, i8 2, float %178)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 0, float %179)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 1, float %180)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 1, i8 2, float %181)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 0, float %182)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 1, float %183)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 2, i8 2, float %184)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 0, float %185)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 1, float %186)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 2, i32 3, i8 2, float %187)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 0, float %188)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 0, float %189)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 0, float %190)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 0, i8 1, float %191)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 1, i8 1, float %192)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 2, i8 1, float %193)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 0, float %194)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 0, float %195)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 0, float %196)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 3, i8 1, float %197)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 4, i8 1, float %198)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 3, i32 5, i8 1, float %199)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 0, float %67)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 1, float %68)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 0, i8 2, float %69)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 0, float %70)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 1, float %71)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 1, i8 2, float %72)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 0, float %200)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 1, float %201)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 2, i8 2, float %202)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 0, float %203)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 1, float %204)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 4, i32 3, i8 2, float %205)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 0, float %154)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 0, float %157)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 0, float %160)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 0, i8 1, float %163)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 1, i8 1, float %166)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 5, i32 2, i8 1, float %169)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  call void @dx.op.storeOutput.f32(i32 5, i32 6, i32 0, i8 0, float %79)  ; StoreOutput(outputSigId,rowIndex,colIndex,value)
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.viewIdState = !{!7}
!dx.entryPoints = !{!8}

!0 = !{!"slag"}
!1 = !{i32 1, i32 0}
!2 = !{i32 1, i32 8}
!3 = !{!"ds", i32 6, i32 0}
!4 = !{null, null, !5, null}
!5 = !{!6}
!6 = !{i32 0, %globalParams* undef, !"globalParams", i32 0, i32 0, i32 1, i32 8, null}
!7 = !{[297 x i32] [i32 67, i32 67, i32 1, i32 0, i32 0, i32 2, i32 0, i32 0, i32 4, i32 0, i32 0, i32 8, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 128, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 1904, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 -143167488, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 -268435456, i32 209919, i32 0, i32 -268435456, i32 209919, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1048576, i32 0, i32 0, i32 2097152, i32 0, i32 0, i32 4194304, i32 0, i32 0, i32 0, i32 0, i32 0, i32 16777216, i32 0, i32 0, i32 33554432, i32 0, i32 0, i32 67108864, i32 0, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 0, i32 0, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 0, i32 1879048192, i32 7, i32 31, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 0, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0, i32 125267968, i32 0, i32 0]}
!8 = !{void ()* @surface, !"surface", !9, !4, !35}
!9 = !{!10, !28, !30}
!10 = !{!11, !14, !17, !19, !22, !23, !25}
!11 = !{i32 0, !"SV_Position", i8 9, i8 3, !12, i8 4, i32 1, i8 4, i32 0, i8 0, !13}
!12 = !{i32 0}
!13 = !{i32 3, i32 15}
!14 = !{i32 1, !"ONE", i8 9, i8 0, !15, i8 2, i32 2, i8 3, i32 1, i8 0, !16}
!15 = !{i32 0, i32 1}
!16 = !{i32 3, i32 7}
!17 = !{i32 2, !"ROWS", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 3, i8 0, !16}
!18 = !{i32 0, i32 1, i32 2, i32 3}
!19 = !{i32 3, !"COLUMNS", i8 9, i8 0, !20, i8 2, i32 6, i8 2, i32 7, i8 0, !21}
!20 = !{i32 0, i32 1, i32 2, i32 3, i32 4, i32 5}
!21 = !{i32 3, i32 3}
!22 = !{i32 4, !"PART", i8 9, i8 0, !18, i8 2, i32 4, i8 3, i32 13, i8 0, !16}
!23 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, null}
!24 = !{i32 4, i32 5, i32 6}
!25 = !{i32 6, !"PART", i8 9, i8 0, !26, i8 2, i32 1, i8 1, i32 1, i8 3, !27}
!26 = !{i32 7}
!27 = !{i32 3, i32 1}
!28 = !{!11, !14, !17, !19, !22, !29, !25}
!29 = !{i32 5, !"PART", i8 9, i8 0, !24, i8 2, i32 3, i8 2, i32 7, i8 2, !21}
!30 = !{!31, !33, !34}
!31 = !{i32 0, !"SV_TessFactor", i8 9, i8 25, !32, i8 0, i32 3, i8 1, i32 0, i8 3, null}
!32 = !{i32 0, i32 1, i32 2}
!33 = !{i32 1, !"SV_InsideTessFactor", i8 9, i8 26, !12, i8 0, i32 1, i8 1, i32 3, i8 0, null}
!34 = !{i32 2, !"TURNS", i8 9, i8 0, !18, i8 0, i32 4, i8 3, i32 4, i8 0, !16}
!35 = !{i32 2, !36}
!36 = !{i32 2, i32 3}
